//! Protocol limits (reference `PROTOCOL_V4_LIMITS`). Both sides must enforce the same numbers.
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;
pub const ASSEMBLY_MAX_BYTES: usize = 16 * 1024 * 1024;
pub const ASSEMBLY_MAX_FRAGMENTS: usize = 1024;
pub const ASSEMBLY_MAX_CONCURRENT: usize = 32;
pub const ASSEMBLY_MAX_STAGED_BYTES: usize = 32 * 1024 * 1024;
pub const ASSEMBLY_TIMEOUT_MS: u64 = 30_000;
pub const TRANSPORT_ENVELOPE_ID_MAX_CHARS: usize = 256;
pub const SUBSCRIBER_BUFFER_MAX_OPS: usize = 500;
pub const SUBSCRIBER_BUFFER_MAX_BYTES: usize = 1024 * 1024;
pub const EVENT_RETENTION_PER_SESSION: usize = 2000;
pub const SNAPSHOT_TAIL_WINDOW_ROWS: usize = 60;
pub const ROWS_RANGE_MAX_LIMIT: usize = 200;
pub const TOOL_OUTPUT_HEAD_BYTES: usize = 32 * 1024;
pub const TOOL_OUTPUT_TAIL_BYTES: usize = 32 * 1024;
pub const PENDING_COMMANDS_DISPLAY_MAX: usize = 32;
pub const COMMAND_PENDING_TTL_MS: u64 = 24 * 60 * 60 * 1000;
pub const IDEMPOTENCY_TABLE_PER_SESSION: usize = 512;
pub const CONVERSATION_QUERY_TIMEOUT_MS: u64 = 10_000;
pub const ATTACHMENT_MAX_BYTES: usize = 20 * 1024 * 1024;
pub const ATTACHMENT_CHUNK_MAX_BYTES: usize = 512 * 1024;
pub const ATTACHMENT_UPLOAD_MAX_CHUNKS: usize = 64;
pub const ATTACHMENT_UPLOAD_MAX_CONCURRENT: usize = 16;
pub const ATTACHMENT_UPLOAD_MAX_STAGED_BYTES: usize = 64 * 1024 * 1024;
pub const ATTACHMENT_UPLOAD_TTL_MS: u64 = 30 * 60_000;
pub const WS_PING_INTERVAL_MS: u64 = 15_000;
pub const WS_PONG_TIMEOUT_MS: u64 = 45_000;
pub const RESYNC_FIRST_FRAME_DEADLINE_MS: u64 = 30_000;
// Reconnect/retry schedules live in `crate::backoff` (ground truth: original app v4 stores).
/// Max size of one JSON WebSocket text message accepted by the REEV transport.
pub const MAX_WS_MESSAGE_BYTES: usize = MAX_FRAME_BYTES;
