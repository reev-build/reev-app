//! Golden request bodies: exact wire JSON for the Anthropic text-block shape (always blocks, cache_control on the
//! last block, empty tool lists dropped) and the media blocks (image/document) across all three APIs.
use reev_agent_models::anthropic;
use reev_agent_models::media::*;
use reev_agent_models::openai;
use reev_agent_models::types::{ApiType, ToolChoice, TurnRequest};
use serde_json::{json, Value};

fn treq(messages: Vec<Value>) -> TurnRequest { TurnRequest::new("You are helpful.", messages) }
fn user_text(t: &str) -> Value { json!({"role":"user","content":[{"type":"text","text":t}]}) }

#[test]
fn anthropic_text_is_always_block_form_and_breakpoint_moves_to_the_last_block() {
    let mut r = treq(vec![
        json!({"role":"user","content":"plain string content"}),
        json!({"role":"assistant","content":[{"type":"text","text":"hi there"}],"cache_control":{"type":"ephemeral"}}),
        user_text("next"),
    ]);
    r.tools = vec![json!({"name":"read","description":"Read a file","input_schema":{"type":"object","properties":{"path":{"type":"string"}}}})];
    r.tool_choice = ToolChoice::Required;
    r.reasoning_level = "disabled".into();
    r.max_output_tokens = 4096;
    let b = anthropic::build_body("glm-test", &r);
    let want = json!({
        "model": "glm-test",
        "stream": true,
        "system": [{"type":"text","text":"You are helpful.","cache_control":{"type":"ephemeral"}}],
        "messages": [
            {"role":"user","content":[{"type":"text","text":"plain string content"}]},
            {"role":"assistant","content":[{"type":"text","text":"hi there","cache_control":{"type":"ephemeral"}}]},
            {"role":"user","content":[{"type":"text","text":"next","cache_control":{"type":"ephemeral"}}]}
        ],
        "tools": [{"name":"read","description":"Read a file","input_schema":{"type":"object","properties":{"path":{"type":"string"}}},"cache_control":{"type":"ephemeral"}}],
        "tool_choice": {"type":"any"}
    });
    assert_eq!(b, want);
}

#[test]
fn anthropic_empty_tools_and_empty_string_content_are_dropped_not_reblocked() {
    let mut r = treq(vec![json!({"role":"user","content":""})]);
    r.cache = false;
    let b = anthropic::build_body("m", &r);
    assert_eq!(b["messages"], json!([{"role":"user","content":""}]), "empty strings are left alone (empty text blocks are rejected)");
    assert!(b.get("tools").is_none() && b.get("tool_choice").is_none());
    assert_eq!(b["system"], json!([{"type":"text","text":"You are helpful."}]), "no cache flag: system is a block without cache_control");
}

#[test]
fn media_blocks_pass_through_anthropic_and_map_on_openai() {
    use base64::Engine;
    let png = [0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let pdf = b"%PDF-1.7 fake".to_vec();
    let b64 = |v: &[u8]| base64::engine::general_purpose::STANDARD.encode(v);
    let mut w = vec![json!({"role":"user","content":[
        {"type":"text","text":format!("[Attachment (image): a.png ref=data:image/png;base64,{}]", b64(&png))},
        {"type":"text","text":format!("[Attachment (pdf): spec.pdf ref=data:application/pdf;base64,{}]", b64(&pdf))},
        {"type":"text","text":"what do these say?"}
    ]})];
    let r = LocalResolver::default();
    assert_eq!(resolve_attachments(&mut w, ApiType::AnthropicMessages, MediaCaps { image: true, pdf: true, video: false }, &r), 2);

    let mut t = treq(w.clone());
    t.cache = false;
    let a = anthropic::build_body("m", &t);
    assert_eq!(a["messages"][0]["content"], json!([
        {"type":"image","source":{"type":"base64","media_type":"image/png","data":b64(&png)}},
        {"type":"document","source":{"type":"base64","media_type":"application/pdf","data":b64(&pdf)}},
        {"type":"text","text":"what do these say?"}
    ]));

    // OpenAI-bound wire keeps the document title as the file name
    let mut w2 = vec![w[0].clone()];
    w2[0]["content"][1] = json!({"type":"document","title":"spec.pdf","source":{"type":"base64","media_type":"application/pdf","data":b64(&pdf)}});
    let mut t = treq(w2);
    t.cache = false;
    let c = openai::build_chat_body("m", &t);
    assert_eq!(c["messages"][1]["content"], json!([
        {"type":"image_url","image_url":{"url":format!("data:image/png;base64,{}", b64(&png))}},
        {"type":"file","file":{"filename":"spec.pdf","file_data":format!("data:application/pdf;base64,{}", b64(&pdf))}},
        {"type":"text","text":"what do these say?"}
    ]));
    assert_eq!(c["messages"][0], json!({"role":"system","content":"You are helpful."}));

    let p = openai::build_responses_body("m", &t);
    assert_eq!(p["input"], json!([
        {"role":"user","content":[{"type":"input_image","image_url":format!("data:image/png;base64,{}", b64(&png))}]},
        {"role":"user","content":[{"type":"input_file","filename":"spec.pdf","file_data":format!("data:application/pdf;base64,{}", b64(&pdf))}]},
        {"role":"user","content":[{"type":"input_text","text":"what do these say?"}]}
    ]));
    assert_eq!(p["instructions"], "You are helpful.");
}

#[test]
fn refusal_notes_are_text_blocks_in_place() {
    let mut w = vec![json!({"role":"user","content":[{"type":"text","text":"[Attachment (video): v.mp4 ref=data:video/mp4;base64,AAAA]"}]})];
    resolve_attachments(&mut w, ApiType::AnthropicMessages, MediaCaps { image: true, pdf: true, video: false }, &LocalResolver::default());
    let mut t = treq(w);
    t.cache = false;
    let a = anthropic::build_body("m", &t);
    assert_eq!(a["messages"][0]["content"], json!([{"type":"text","text":"[Attachment (video): v.mp4 was not sent to the model: video input is not supported by this provider]"}]));
}
