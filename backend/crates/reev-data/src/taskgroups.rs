//! Controller-owned task groups over the legacy tables (task-groups/repository.ts + index.ts service validation).
//! Synchronous SQLite transactions (BEGIN IMMEDIATE); never touches task facts.
use crate::error::{DataError, Result};
use crate::identity::*;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn rule<T>(m: &str) -> Result<T> {
    Err(DataError::Rule(m.to_string()))
}

/// A user-created group of tasks, as stored in the controller's group table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskGroup {
    /// Group id.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Color name, one of [`GROUP_COLORS`].
    pub color: String,
    /// Creation time, epoch milliseconds.
    pub created_at: i64,
    /// Last update time, epoch milliseconds.
    pub updated_at: i64,
}
/// Identifies one task across hosts and workspaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupTaskRef {
    /// Host the task lives on (`local` or a remote host id).
    pub host_id: String,
    /// Workspace path of the task.
    pub workspace_path: String,
    /// Workspace identity; remote identities encode the host and must agree with `host_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_identity: Option<String>,
    /// Task id within the workspace.
    pub task_id: String,
}
/// A node in the group ordering: either a group or a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupNode {
    /// A group, by id.
    Group(String),
    /// A task, by reference.
    Task(GroupTaskRef),
}
/// Membership row placing a task in a group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    /// Owning group id.
    pub group_id: String,
    /// Workspace key of the task (see [`group_task_key`]).
    pub workspace_key: String,
    /// Task id.
    pub task_id: String,
    /// Position among the group's members.
    pub sort_order: i64,
}
/// One entry of the top-level order: a group or an ungrouped task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderNode {
    /// Either `group` or `task`.
    #[serde(rename = "type")]
    pub node_type: String, // "group" | "task"
    /// Group id, or the task key for tasks.
    pub key: String,
    /// Position in the top-level order.
    #[serde(rename = "sortOrder")]
    pub sort_order: i64,
}
/// Full snapshot of groups, memberships and top-level order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskGroupStructure {
    /// All groups.
    pub groups: Vec<TaskGroup>,
    /// All memberships.
    pub members: Vec<Member>,
    /// Top-level order entries.
    pub order: Vec<OrderNode>,
}
/// Where to place a node relative to another one.
#[derive(Debug, Clone)]
pub struct Anchor {
    /// The reference node.
    pub node: GroupNode,
    /// Place after the reference node when true, before it when false.
    pub after: bool,
}
/// Request to move a group or a task, optionally into a group.
#[derive(Debug, Clone)]
pub struct MoveGroupNode {
    /// The node being moved.
    pub node: GroupNode,
    /// A mismatch means another client already reorganised; stale UI must not overwrite it.
    pub source_group_id: Option<String>,
    /// Destination group; `None` moves to the top level.
    pub group_id: Option<String>,
    /// Position relative to a sibling; `None` appends.
    pub anchor: Option<Anchor>,
}
/// Authoritative facts about a task, supplied by the host when validating.
#[derive(Debug, Clone)]
pub struct GroupTaskFact {
    /// The task reference.
    pub task: GroupTaskRef,
    /// Cron automation id; tasks with one are admitted into the default cron group.
    pub cron_automation_id: Option<String>,
    /// Off-peak task id; tasks with one are admitted into the default off-peak group.
    pub off_peak_task_id: Option<String>,
    /// Task creation time, if known.
    pub created_at: Option<i64>,
    /// True when the task is archived.
    pub archived: bool,
    /// True when the task is deleted.
    pub deleted: bool,
}
impl GroupTaskFact {
    /// Fact for `task` with no automation ids, unknown creation time, not archived and not deleted.
    pub fn new(task: GroupTaskRef) -> Self {
        Self { task, cron_automation_id: None, off_peak_task_id: None, created_at: None, archived: false, deleted: false }
    }
}
/// Request to place a newly created task, with an idempotency id.
#[derive(Debug, Clone)]
pub struct Placement {
    /// The new task.
    pub task: GroupTaskRef,
    /// Group to place it in, or `None` for top level.
    pub group_id: Option<String>,
    /// Creation id, recorded once on the admission row (an existing one is not overwritten).
    pub creation_id: String,
}

/// `JSON.stringify([resolveWorkspaceKey(task), taskId])`
pub fn group_task_key(task: &GroupTaskRef) -> String {
    key_of(&resolve_workspace_key(&task.workspace_path, task.workspace_identity.as_deref()), &task.task_id)
}
fn key_of(workspace_key: &str, task_id: &str) -> String {
    serde_json::to_string(&[workspace_key, task_id]).expect("string array serialises")
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Ordered {
    is_group: bool,
    key: String,
}
impl Ordered {
    fn of(node: &GroupNode) -> Self {
        match node {
            GroupNode::Group(id) => Ordered { is_group: true, key: id.clone() },
            GroupNode::Task(t) => Ordered { is_group: false, key: group_task_key(t) },
        }
    }
}

/// Synchronous repository over the group tables. Methods run in `BEGIN IMMEDIATE` transactions.
pub struct TaskGroupRepository<'c> {
    db: &'c Connection,
    now: Box<dyn Fn() -> i64 + 'c>,
    new_id: Box<dyn Fn() -> String + 'c>,
}

impl<'c> TaskGroupRepository<'c> {
    /// Repository over `db` using the system clock and random UUID ids.
    pub fn new(db: &'c Connection) -> Self {
        Self {
            db,
            now: Box::new(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)),
            new_id: Box::new(|| uuid::Uuid::new_v4().to_string()),
        }
    }
    /// Like [`Self::new`] but with an injected clock (epoch ms), for deterministic tests.
    pub fn with_clock(db: &'c Connection, now: impl Fn() -> i64 + 'c) -> Self {
        let mut r = Self::new(db);
        r.now = Box::new(now);
        r
    }
    /// Replace the id generator, for deterministic tests.
    pub fn with_id_gen(mut self, g: impl Fn() -> String + 'c) -> Self {
        self.new_id = Box::new(g);
        self
    }

    fn transaction<T>(&self, run: impl FnOnce() -> Result<T>) -> Result<T> {
        let own = self.db.is_autocommit();
        if own {
            self.db.execute_batch("BEGIN IMMEDIATE")?;
        }
        match run() {
            Ok(v) => {
                if own {
                    self.db.execute_batch("COMMIT")?;
                }
                Ok(v)
            }
            Err(e) => {
                if own && !self.db.is_autocommit() {
                    let _ = self.db.execute_batch("ROLLBACK");
                }
                Err(e)
            }
        }
    }

    /// Read groups, members and order in one consistent snapshot. Never writes.
    pub fn read(&self) -> Result<TaskGroupStructure> {
        let own = self.db.is_autocommit();
        if own {
            self.db.execute_batch("BEGIN")?;
        }
        let r = (|| -> Result<TaskGroupStructure> {
            let groups = self
                .db
                .prepare("SELECT group_id,title,coalesce(color,'gray'),created_at,updated_at FROM task_groups ORDER BY created_at,group_id")?
                .query_map([], |r| Ok(TaskGroup { id: r.get(0)?, title: r.get(1)?, color: r.get(2)?, created_at: r.get(3)?, updated_at: r.get(4)? }))?
                .collect::<std::result::Result<_, _>>()?;
            let members = self
                .db
                .prepare("SELECT group_id,workspace_key,task_id,coalesce(sort_order,-added_at) AS sortOrder FROM task_group_members ORDER BY sortOrder,workspace_key,task_id")?
                .query_map([], |r| Ok(Member { group_id: r.get(0)?, workspace_key: r.get(1)?, task_id: r.get(2)?, sort_order: r.get(3)? }))?
                .collect::<std::result::Result<_, _>>()?;
            let order = self
                .db
                .prepare("SELECT node_type,node_key,sort_order FROM task_group_view_node_orders ORDER BY sort_order,node_type,node_key")?
                .query_map([], |r| Ok(OrderNode { node_type: r.get(0)?, key: r.get(1)?, sort_order: r.get(2)? }))?
                .collect::<std::result::Result<_, _>>()?;
            Ok(TaskGroupStructure { groups, members, order })
        })();
        if own {
            let _ = self.db.execute_batch("COMMIT");
        }
        r
    }

    fn has_group(&self, id: &str) -> Result<bool> {
        Ok(self.db.query_row("SELECT 1 FROM task_groups WHERE group_id=?", [id], |_| Ok(())).optional()?.is_some())
    }
    fn parent(&self, task: &GroupTaskRef) -> Result<Option<String>> {
        let wk = resolve_workspace_key(&task.workspace_path, task.workspace_identity.as_deref());
        Ok(self
            .db
            .query_row("SELECT group_id FROM task_group_members WHERE workspace_key=? AND task_id=?", params![wk, task.task_id], |r| r.get(0))
            .optional()?)
    }
    fn children(&self, group_id: Option<&str>) -> Result<Vec<Ordered>> {
        let s = self.read()?;
        if let Some(g) = group_id {
            return Ok(s.members.iter().filter(|m| m.group_id == g).map(|m| Ordered { is_group: false, key: key_of(&m.workspace_key, &m.task_id) }).collect());
        }
        let members: std::collections::HashSet<String> = s.members.iter().map(|m| key_of(&m.workspace_key, &m.task_id)).collect();
        let groups: std::collections::HashSet<&str> = s.groups.iter().map(|g| g.id.as_str()).collect();
        let nodes: Vec<Ordered> = s
            .order
            .iter()
            .filter(|n| if n.node_type == "group" { groups.contains(n.key.as_str()) } else { !members.contains(&n.key) })
            .map(|n| Ordered { is_group: n.node_type == "group", key: n.key.clone() })
            .collect();
        let ordered: std::collections::HashSet<String> = nodes.iter().filter(|n| n.is_group).map(|n| n.key.clone()).collect();
        let mut out = nodes;
        out.extend(s.groups.iter().filter(|g| !ordered.contains(&g.id)).map(|g| Ordered { is_group: true, key: g.id.clone() }));
        Ok(out)
    }
    fn write_order(&self, nodes: &[Ordered], group_id: Option<&str>) -> Result<()> {
        let now = (self.now)();
        for (position, node) in nodes.iter().enumerate() {
            let position = position as i64;
            if let Some(g) = group_id {
                let (wk, tid): (String, String) = serde_json::from_str(&node.key)?;
                self.db.execute(
                    "UPDATE task_group_members SET sort_order=?,updated_at=? WHERE group_id=? AND workspace_key=? AND task_id=?",
                    params![position, now, g, wk, tid],
                )?;
            } else {
                self.db.execute(
                    "INSERT INTO task_group_view_node_orders(node_type,node_key,sort_order,created_at,updated_at) VALUES(?,?,?,?,?) ON CONFLICT(node_type,node_key) DO UPDATE SET sort_order=excluded.sort_order,updated_at=excluded.updated_at",
                    params![if node.is_group { "group" } else { "task" }, node.key, position, now, now],
                )?;
            }
        }
        Ok(())
    }

    /// `title`: raw input (`input.title?.trim()` semantics applied here).
    pub fn save(&self, id: Option<&str>, title: Option<&str>, color: Option<&str>) -> Result<TaskGroup> {
        self.transaction(|| {
            let previous = match id {
                Some(i) => match self.read()?.groups.into_iter().find(|g| g.id == i) {
                    Some(g) => Some(g),
                    None => return rule("task-group.not-found"),
                },
                None => None,
            };
            let group = TaskGroup {
                id: previous.as_ref().map(|p| p.id.clone()).unwrap_or_else(|| (self.new_id)()),
                title: match title {
                    Some(t) => js_trim(t).to_string(),
                    None => previous.as_ref().map(|p| p.title.clone()).unwrap_or_else(|| "New group".into()),
                },
                color: color.map(String::from).or_else(|| previous.as_ref().map(|p| p.color.clone())).unwrap_or_else(|| "gray".into()),
                created_at: previous.as_ref().map(|p| p.created_at).unwrap_or_else(|| (self.now)()),
                updated_at: (self.now)(),
            };
            if group.title.is_empty() {
                return rule("task-group.title-required");
            }
            self.db.execute(
                "INSERT INTO task_groups(group_id,title,color,created_at,updated_at) VALUES(?,?,?,?,?) ON CONFLICT(group_id) DO UPDATE SET title=excluded.title,color=excluded.color,updated_at=excluded.updated_at",
                params![group.id, group.title, group.color, group.created_at, group.updated_at],
            )?;
            if previous.is_none() {
                let mut nodes = vec![Ordered { is_group: true, key: group.id.clone() }];
                nodes.extend(self.children(None)?.into_iter().filter(|n| n.key != group.id));
                self.write_order(&nodes, None)?;
            }
            Ok(group)
        })
    }

    /// Delete a group. Its members take the group's slot in the top-level order and are marked user-organized. Unknown id is a no-op.
    pub fn ungroup(&self, id: &str) -> Result<()> {
        self.transaction(|| {
            if !self.has_group(id)? {
                return Ok(());
            }
            let members = self.children(Some(id))?;
            let mut root = vec![];
            for node in self.children(None)? {
                if node.is_group && node.key == id {
                    root.extend(members.iter().cloned());
                } else {
                    root.push(node);
                }
            }
            for m in &members {
                let (wk, tid): (String, String) = serde_json::from_str(&m.key)?;
                self.mark_organized(&wk, &tid)?;
            }
            self.db.execute("DELETE FROM task_group_members WHERE group_id=?", [id])?;
            self.db.execute("DELETE FROM task_groups WHERE group_id=?", [id])?;
            self.db.execute("DELETE FROM task_group_view_node_orders WHERE node_type='group' AND node_key=?", [id])?;
            self.write_order(&root, None)
        })
    }

    fn mark_organized(&self, wk: &str, task_id: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO task_group_admissions(workspace_key,task_id,user_organized) VALUES(?,?,1) ON CONFLICT(workspace_key,task_id) DO UPDATE SET user_organized=1",
            params![wk, task_id],
        )?;
        Ok(())
    }

    /// Move a group or task, optionally into a group and next to an anchor. Fails when `source_group_id` no longer matches.
    pub fn move_node(&self, input: &MoveGroupNode) -> Result<()> {
        self.transaction(|| self.move_inside(input, true))
    }

    fn move_inside(&self, input: &MoveGroupNode, manual: bool) -> Result<()> {
        let node = Ordered::of(&input.node);
        let parent = match &input.node {
            GroupNode::Task(t) => self.parent(t)?,
            GroupNode::Group(_) => None,
        };
        if parent != input.source_group_id {
            return rule("task-group.stale-source");
        }
        if let GroupNode::Group(gid) = &input.node {
            if input.group_id.is_some() || !self.has_group(gid)? {
                return rule("task-group.invalid-group");
            }
        }
        if let Some(g) = &input.group_id {
            if !self.has_group(g)? {
                return rule("task-group.not-found");
            }
        }
        let mut destination: Vec<Ordered> = self.children(input.group_id.as_deref())?.into_iter().filter(|c| *c != node).collect();
        let anchor = input.anchor.as_ref().map(|a| Ordered::of(&a.node));
        let index: i64 = match &anchor {
            Some(a) => destination.iter().position(|c| c == a).map(|p| p as i64).unwrap_or(-1),
            None => 0,
        };
        if index < 0 {
            return rule("task-group.stale-anchor");
        }
        let at = index as usize + usize::from(input.anchor.as_ref().is_some_and(|a| a.after));
        destination.insert(at, node);
        if let GroupNode::Task(task) = &input.node {
            let wk = resolve_workspace_key(&task.workspace_path, task.workspace_identity.as_deref());
            if manual {
                self.mark_organized(&wk, &task.task_id)?;
            }
            self.db.execute("DELETE FROM task_group_members WHERE workspace_key=? AND task_id=?", params![wk, task.task_id])?;
            if let Some(g) = &input.group_id {
                let now = (self.now)();
                self.db.execute(
                    "INSERT INTO task_group_members(group_id,workspace_key,workspace_path,workspace_identity,task_id,sort_order,added_at,created_at,updated_at) VALUES(?,?,?,?,?,0,?,?,?)",
                    params![g, wk, task.workspace_path, task.workspace_identity, task.task_id, now, now, now],
                )?;
            }
        }
        self.write_order(&destination, input.group_id.as_deref())
    }

    /// First registration of host-verified task facts. Reading structure never writes.
    pub fn admit(&self, tasks: &[GroupTaskFact], placement: Option<&Placement>) -> Result<()> {
        self.transaction(|| {
            // Batch discovery: oldest first so the newest end on top; later activity never reorders known nodes.
            let mut sorted: Vec<&GroupTaskFact> = tasks.iter().collect();
            sorted.sort_by_key(|t| t.created_at.unwrap_or(0)); // stable, like JS sort
            for fact in sorted {
                let task = &fact.task;
                let wk = resolve_workspace_key(&task.workspace_path, task.workspace_identity.as_deref());
                let key = group_task_key(task);
                if fact.deleted {
                    self.db.execute("DELETE FROM task_group_members WHERE workspace_key=? AND task_id=?", params![wk, task.task_id])?;
                    self.db.execute("DELETE FROM task_group_view_node_orders WHERE node_type='task' AND node_key=?", [&key])?;
                    // A late delete fact leaves a tombstone: later projections without `deleted` must not re-admit.
                    self.mark_organized(&wk, &task.task_id)?;
                    continue;
                }
                let mut admission: Option<(Option<String>, bool, Option<String>)> = self
                    .db
                    .query_row(
                        "SELECT system_kind,user_organized,creation_id FROM task_group_admissions WHERE workspace_key=? AND task_id=?",
                        params![wk, task.task_id],
                        |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0, r.get(2)?)),
                    )
                    .optional()?;
                if admission.is_none() {
                    let legacy = self.parent(task)?.is_some()
                        || self
                            .db
                            .query_row("SELECT 1 FROM task_group_view_node_orders WHERE node_type='task' AND node_key=?", [&key], |_| Ok(()))
                            .optional()?
                            .is_some();
                    self.db.execute(
                        "INSERT INTO task_group_admissions(workspace_key,task_id,user_organized) VALUES(?,?,?)",
                        params![wk, task.task_id, i64::from(legacy)],
                    )?;
                    admission = Some((None, legacy, None));
                    if !legacy {
                        // A single top slot on first discovery avoids quadratic rewrites on large databases.
                        let order: i64 = self.db.query_row("SELECT coalesce(min(sort_order),0)-1 FROM task_group_view_node_orders", [], |r| r.get(0))?;
                        let now = (self.now)();
                        self.db.execute(
                            "INSERT INTO task_group_view_node_orders(node_type,node_key,sort_order,created_at,updated_at) VALUES('task',?,?,?,?)",
                            params![key, order, now, now],
                        )?;
                    }
                }
                let (system_kind_db, user_organized, creation_id) = admission.expect("set above");
                let system_kind = if fact.cron_automation_id.as_deref().is_some_and(|s| !s.is_empty()) {
                    Some("cron")
                } else if fact.off_peak_task_id.as_deref().is_some_and(|s| !s.is_empty()) {
                    Some("off-peak")
                } else {
                    None
                };
                if let (Some(kind), None) = (system_kind, &system_kind_db) {
                    self.db.execute("UPDATE task_group_admissions SET system_kind=? WHERE workspace_key=? AND task_id=?", params![kind, wk, task.task_id])?;
                    // Only the first type confirmation files the task; reading must never "self-heal" over user organisation.
                    if !user_organized && !fact.archived && self.parent(task)?.is_none() {
                        let id = if kind == "cron" { CRON_DEFAULT_GROUP_ID } else { OFF_PEAK_DEFAULT_GROUP_ID };
                        if !self.has_group(id)? {
                            let now = (self.now)();
                            self.db.execute(
                                "INSERT INTO task_groups VALUES(?,?,?,?,?)",
                                params![id, kind, if kind == "cron" { "blue" } else { "purple" }, now, now],
                            )?;
                            let mut nodes = vec![Ordered { is_group: true, key: id.to_string() }];
                            nodes.extend(self.children(None)?.into_iter().filter(|n| n.key != id));
                            self.write_order(&nodes, None)?;
                        }
                        self.move_inside(
                            &MoveGroupNode { node: GroupNode::Task(task.clone()), source_group_id: None, group_id: Some(id.to_string()), anchor: None },
                            false,
                        )?;
                    }
                }
                if let Some(p) = placement {
                    if group_task_key(&p.task) == key && creation_id.is_none() {
                        if !user_organized {
                            let gid = match &p.group_id {
                                Some(g) if self.has_group(g)? => Some(g.clone()),
                                _ => None,
                            };
                            self.move_inside(
                                &MoveGroupNode { node: GroupNode::Task(task.clone()), source_group_id: self.parent(task)?, group_id: gid, anchor: None },
                                true,
                            )?;
                        }
                        self.db.execute(
                            "UPDATE task_group_admissions SET creation_id=? WHERE workspace_key=? AND task_id=?",
                            params![p.creation_id, wk, task.task_id],
                        )?;
                    }
                }
            }
            Ok(())
        })
    }
}

// ---- service validation layer (index.ts `createTaskGroupService`) ----

/// Allowed group colors.
pub const GROUP_COLORS: [&str; 7] = ["gray", "red", "orange", "yellow", "green", "blue", "purple"];

fn validate_ref(t: &GroupTaskRef) -> Result<()> {
    if t.host_id.is_empty() || t.workspace_path.is_empty() || t.task_id.is_empty() {
        return rule("invalid task reference");
    }
    if let Some(i) = &t.workspace_identity {
        if js_trim(i).is_empty() {
            return rule("invalid task reference");
        }
    }
    let host = remote_host_id_from_workspace_identity(t.workspace_identity.as_deref().unwrap_or("")).unwrap_or_else(|| "local".into());
    if host != t.host_id {
        return rule("task-group.host-identity-mismatch");
    }
    Ok(())
}
fn validate_node(n: &GroupNode) -> Result<()> {
    match n {
        GroupNode::Group(id) if id.is_empty() => rule("invalid group id"),
        GroupNode::Task(t) => validate_ref(t),
        _ => Ok(()),
    }
}

/// Hooks the host supplies: authoritative task lookup and the post-change notification.
pub trait ServiceHost {
    /// Return host-verified facts for `refs`. Missing tasks are simply absent.
    fn resolve_tasks(&self, refs: &[GroupTaskRef]) -> Result<Vec<GroupTaskFact>>;
    /// Called after a successful change so the host can notify clients.
    fn after_change(&self) -> Result<()>;
}

/// Validating service layer: checks references, colors and host facts, then delegates to the repository.
pub struct TaskGroupService<'c, H: ServiceHost> {
    /// Connection to the controller database.
    pub db: &'c Connection,
    /// Host hooks for task lookup and change notification.
    pub host: H,
}
fn fact_matches(f: &GroupTaskFact, r: &GroupTaskRef) -> bool {
    group_task_key(&f.task) == group_task_key(r) && f.task.host_id == r.host_id && f.task.workspace_path == r.workspace_path
}
impl<'c, H: ServiceHost> TaskGroupService<'c, H> {
    fn repo(&self) -> TaskGroupRepository<'c> {
        TaskGroupRepository::new(self.db)
    }
    /// Read the full structure.
    pub fn read(&self) -> Result<TaskGroupStructure> {
        self.repo().read()
    }
    /// Create a group (`id` None) or update one. Title is trimmed and must be 1 to 200 UTF-16 units; color must be in [`GROUP_COLORS`].
    pub fn save(&self, id: Option<&str>, title: Option<&str>, color: Option<&str>) -> Result<TaskGroup> {
        if id.is_some_and(str::is_empty) {
            return rule("invalid group id");
        }
        if let Some(t) = title {
            let n = js_trim(t).chars().map(char::len_utf16).sum::<usize>();
            if !(1..=200).contains(&n) {
                return rule("invalid group title");
            }
        }
        if color.is_some_and(|c| !GROUP_COLORS.contains(&c)) {
            return rule("invalid group color");
        }
        let g = self.repo().save(id, title.map(js_trim), color)?;
        self.host.after_change()?;
        Ok(g)
    }
    /// Validate then delete the group via [`TaskGroupRepository::ungroup`].
    pub fn ungroup(&self, id: &str) -> Result<()> {
        if id.is_empty() {
            return rule("invalid group id");
        }
        self.repo().ungroup(id)?;
        self.host.after_change()
    }
    /// Validate nodes, require every task to be live (not deleted or archived) per the host, then move.
    pub fn move_node(&self, input: &MoveGroupNode) -> Result<()> {
        validate_node(&input.node)?;
        if let Some(a) = &input.anchor {
            validate_node(&a.node)?;
        }
        if input.source_group_id.as_deref() == Some("") || input.group_id.as_deref() == Some("") {
            return rule("invalid group id");
        }
        let mut refs = vec![];
        for n in [Some(&input.node), input.anchor.as_ref().map(|a| &a.node)].into_iter().flatten() {
            if let GroupNode::Task(t) = n {
                refs.push(t.clone());
            }
        }
        let facts = self.host.resolve_tasks(&refs)?;
        if facts.len() != refs.len() || refs.iter().any(|r| !facts.iter().any(|f| fact_matches(f, r) && !f.deleted && !f.archived)) {
            return rule("task-group.task-unavailable");
        }
        self.repo().move_node(input)?;
        self.host.after_change()
    }
    /// Register host-verified tasks (at most 10000) and an optional creation placement. Notifies only when rows changed.
    pub fn admit(&self, tasks: &[GroupTaskRef], placement: Option<&Placement>) -> Result<()> {
        if tasks.len() > 10000 {
            return rule("too many tasks");
        }
        for t in tasks {
            validate_ref(t)?;
        }
        if let Some(p) = placement {
            validate_ref(&p.task)?;
            if p.creation_id.is_empty() || p.group_id.as_deref() == Some("") {
                return rule("invalid placement");
            }
        }
        let facts = self.host.resolve_tasks(tasks)?;
        if let Some(p) = placement {
            if !facts.iter().any(|f| fact_matches(f, &p.task) && !f.deleted) {
                return rule("task-group.created-task-unavailable");
            }
        }
        let before: i64 = self.db.query_row("SELECT total_changes()", [], |r| r.get(0))?;
        self.repo().admit(&facts, placement)?;
        let after: i64 = self.db.query_row("SELECT total_changes()", [], |r| r.get(0))?;
        if after != before {
            self.host.after_change()?;
        }
        Ok(())
    }
}
