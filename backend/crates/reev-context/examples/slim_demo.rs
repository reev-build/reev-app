use serde_json::json;
fn main() {
    let d = "Execute a skill: loads its instructions. Available skills:\n- pdf: Read and fill PDF forms\n- docx: Edit Word documents\n- xlsx: Spreadsheet work\n- release-notes: Draft release notes from commits\n- security-review: Review a diff for vulnerabilities";
    let tools = vec![json!({"name":"Skill","description":d,"input_schema":{"type":"object"}})];
    let out = reev_context::slim_tools(&tools, 220);
    println!("original {} chars:\n{}\n\nsent to the model {} chars:\n{}", d.chars().count(), d, out[0]["description"].as_str().unwrap().chars().count(), out[0]["description"].as_str().unwrap());
}
