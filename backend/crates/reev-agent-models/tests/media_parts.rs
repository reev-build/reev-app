//! Typed media parts: faithful port of the TS reference (transform.ts / media-policy.ts / tool-result-media-projection.ts)
//! with the recorded rulings (sniffed images, video note-only, pdf flag AND first-party, detail ignored).
use reev_agent_models::media::*;
use reev_agent_models::media_parts::*;
use reev_agent_models::types::ApiType;
use serde_json::{json, Value};

const PNG: [u8; 12] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0];
const B64PNG: &str = "iVBORw0KGgoAAAAA"; // PNG bytes above, base64
fn img() -> MediaBlock { MediaBlock::image("image/png", &format!("data:image/png;base64,{B64PNG}")) }
fn pdf() -> MediaBlock { MediaBlock::file("application/pdf", Some("spec.pdf"), Some("data:application/pdf;base64,JVBERi0x")) }
fn vid() -> MediaBlock { MediaBlock::video("video/mp4", "data:video/mp4;base64,AAAAAAAA") }
fn fmt(image: bool, pdf: bool, video: bool) -> InputFormat { InputFormat { text: Some(true), image: Some(image), video: Some(video), audio: None, pdf: Some(pdf) } }
fn pol(api: ApiType, f: Option<InputFormat>) -> MediaPolicy { MediaPolicy { input_format: f, api_format: Some(api), pdf_host_ok: true, ..Default::default() } }

#[test]
fn data_url_parsing_matches_the_reference() {
    assert_eq!(data_url_to_data("data:IMAGE/PNG;base64,QUJD"), Some(("image/png".into(), "QUJD".into())));
    assert_eq!(data_url_to_data("DATA:image/png;charset=x;base64,QUJD").unwrap().0, "image/png");
    assert_eq!(data_url_to_data("data: image/png ;base64,QUJD").unwrap().0, "image/png");
    for bad in ["image/png;base64,QUJD", "data:image/png,QUJD", "data:image/png;base64,", "data:;base64,QUJD", "data:image/png;base64", "data:image/png;base64;x,QUJD", ""] {
        assert!(data_url_to_data(bad).is_none(), "{bad}");
    }
    // payload is not validated by this function (only by parse_image_data_url)
    assert_eq!(data_url_to_data("data:image/png;base64,@@@").unwrap().1, "@@@");
}

#[test]
fn strict_image_data_urls_and_sniffing() {
    let p = parse_image_data_url(&format!(" data:image/JPG;base64,{B64PNG} "), false).unwrap();
    assert_eq!((p.media_type.as_str(), p.base64.as_str()), ("image/jpeg", B64PNG));
    assert_eq!(p.data_url, format!("data:image/jpeg;base64,{B64PNG}"));
    assert!(parse_image_data_url("data:application/pdf;base64,QUJD", false).is_none());
    assert!(parse_image_data_url("data:image/png;base64,QU JD", false).is_none());
    assert_eq!(parse_image_data_url("data:image/png;base64,QU\nJD", true).unwrap().base64, "QUJD");
    assert!(parse_image_data_url("data:image/png;base64,Q", false).is_none(), "len % 4 == 1");
    assert!(parse_image_data_url("data:image/png;base64,QU*D", false).is_none());
    assert!(parse_image_data_url("data:image/png;base64,QUJD===", false).is_none());
    assert_eq!(detect_image_media_type(&PNG), Some("image/png"));
    assert_eq!(detect_image_media_type(&[0xff, 0xd8, 0xff, 0xe0]), Some("image/jpeg"));
    assert_eq!(detect_image_media_type(b"GIF89a"), Some("image/gif"));
    assert_eq!(detect_image_media_type(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
    assert_eq!(detect_image_media_type(b"RIFF\0\0\0\0WAVEfmt "), None);
    assert_eq!(detect_image_media_type(b"%PDF"), None);
}

#[test]
fn placeholders_follow_the_reference_text_rules() {
    assert_eq!(block_to_text(&img()), "[Attached image/png]");
    let named = MediaBlock::Image { media_type: "image/png".into(), data_url: "x".into(), detail: None, source: Some(AttachmentRef { placeholder: Some("a.png".into()) }) };
    assert_eq!(block_to_text(&named), "[Attached image/png: a.png]");
    assert_eq!(block_to_text(&pdf()), "[Attached application/pdf: spec.pdf]");
    let with_text = MediaBlock::File { media_type: "application/pdf".into(), name: Some("s.pdf".into()), uri: None, data_url: Some("d".into()), text: Some("EXTRACTED".into()), source: None };
    assert_eq!(block_to_text(&with_text), "EXTRACTED");
    assert_eq!(block_to_text(&MediaBlock::Reasoning("r".into())), "");
    assert_eq!(block_to_text(&MediaBlock::ResourceLink { uri: "u".into(), name: Some("n".into()), title: None }), "[Resource: n]");
    assert_eq!(content_to_text(&[MediaBlock::Text("a".into()), MediaBlock::Reasoning("r".into()), img()]), "a\n\n[Attached image/png]");
    assert_eq!(assistant_text(&[MediaBlock::Text("a".into()), img(), vid()]), "a\n\n[Attached image/png]\n\n[Attached video/mp4]");
}

#[test]
fn visible_media_predicates_and_gating() {
    let with_text = MediaBlock::File { media_type: "Application/PDF; x=1".into(), name: None, uri: None, data_url: Some("d".into()), text: Some("t".into()), source: None };
    assert!(!is_visible_pdf(&with_text), "non-empty extracted text replaces the pdf data");
    let empty_text = MediaBlock::File { media_type: "Application/PDF; x=1".into(), name: None, uri: None, data_url: Some("d".into()), text: Some(String::new()), source: None };
    assert!(is_visible_pdf(&empty_text), "empty text falls back to file data");
    assert!(!is_visible_pdf(&MediaBlock::file("application/pdf", None, None)));
    assert!(is_visible_video(&MediaBlock::file("VIDEO/mp4", None, Some("d"))));
    assert_eq!(unsupported_kind(&img(), &pol(ApiType::AnthropicMessages, Some(fmt(false, true, true)))), Some("image input"));
    assert_eq!(unsupported_kind(&pdf(), &pol(ApiType::AnthropicMessages, Some(fmt(true, false, false)))), Some("PDF input"));
    assert_eq!(unsupported_kind(&vid(), &pol(ApiType::AnthropicMessages, Some(fmt(true, true, false)))), Some("video input"));
    assert_eq!(unsupported_kind(&img(), &pol(ApiType::AnthropicMessages, None)), None, "no inputFormat = ungated");
    let missing = InputFormat::default();
    assert_eq!(unsupported_kind(&img(), &pol(ApiType::AnthropicMessages, Some(missing))), Some("image input"), "missing flag = unsupported");
    // A4: flag AND first-party host
    let mut p = pol(ApiType::OpenAiChat, Some(fmt(true, true, false)));
    p.pdf_host_ok = false;
    assert_eq!(unsupported_kind(&pdf(), &p), Some("PDF input"));
    assert_eq!(omitted_text(&img(), "image input"), "[Attached image/png]\n[Media omitted from provider request because the selected model does not support image input.]");
}

#[test]
fn user_role_projection_covers_every_branch() {
    let p = pol(ApiType::AnthropicMessages, Some(fmt(true, true, true)));
    assert_eq!(user_blocks(&img(), &p), vec![json!({"type":"image","source":{"type":"base64","media_type":"image/png","data":B64PNG}})]);
    // block media type is used as given (A2 sniffing happens at ingestion)
    assert_eq!(user_blocks(&MediaBlock::image("image/webp", &format!("data:image/png;base64,{B64PNG}")), &p)[0]["source"]["media_type"], "image/webp");
    // pdf: Anthropic has no title; OpenAI-bound wire keeps it
    assert_eq!(user_blocks(&pdf(), &p)[0], json!({"type":"document","source":{"type":"base64","media_type":"application/pdf","data":"JVBERi0x"}}));
    assert_eq!(user_blocks(&pdf(), &pol(ApiType::OpenAiResponses, Some(fmt(true, true, true))))[0]["title"], "spec.pdf");
    // corrupt data
    assert_eq!(user_blocks(&MediaBlock::image("image/png", "nonsense"), &p)[0]["text"], "ERROR: Image file is empty or corrupted. Inform the user.");
    assert_eq!(user_blocks(&MediaBlock::video("video/mp4", "nonsense"), &p)[0]["text"], "ERROR: Video file is empty or corrupted. Inform the user.");
    // a file without usable data degrades silently to its placeholder
    assert_eq!(user_blocks(&MediaBlock::file("application/pdf", Some("a.pdf"), None), &p)[0]["text"], "[Attached application/pdf: a.pdf]");
    // file text wins, even with stripMedia
    let ft = MediaBlock::File { media_type: "application/pdf".into(), name: None, uri: None, data_url: Some("d".into()), text: Some("body".into()), source: None };
    let mut strip = p.clone();
    strip.strip_media = true;
    assert_eq!(user_blocks(&ft, &strip)[0]["text"], "body");
    assert_eq!(user_blocks(&img(), &strip)[0]["text"], "[Attached image/png]");
    // video is gated and, when supported and valid, still a note (ruling A3)
    assert!(user_blocks(&vid(), &p)[0]["text"].as_str().unwrap().starts_with("[Attached video/mp4]"));
    assert!(user_blocks(&vid(), &pol(ApiType::AnthropicMessages, Some(fmt(true, true, false))))[0]["text"].as_str().unwrap().contains("does not support video input"));
    // unsupported image
    assert!(user_blocks(&img(), &pol(ApiType::AnthropicMessages, Some(fmt(false, false, false))))[0]["text"].as_str().unwrap().contains("image input"));
    // non-pdf file with data: no wire shape, placeholder
    assert_eq!(user_blocks(&MediaBlock::file("text/csv", Some("a.csv"), Some("data:text/csv;base64,QQ==")), &p)[0]["text"], "[Attached text/csv: a.csv]");
    // detail is carried and ignored
    let d = MediaBlock::Image { media_type: "image/png".into(), data_url: format!("data:image/png;base64,{B64PNG}"), detail: Some(Detail::High), source: None };
    assert_eq!(user_blocks(&d, &p), user_blocks(&img(), &p));
    // empty text dropped; empty content gets the fallback; resource_link is text; reasoning in user is text
    assert!(user_blocks(&MediaBlock::Text(String::new()), &p).is_empty());
    assert_eq!(user_content(&[MediaBlock::Text(String::new())], &p)[0]["text"], EMPTY_USER_CONTENT_FALLBACK);
    assert_eq!(user_blocks(&MediaBlock::Reasoning("why".into()), &p)[0]["text"], "why");
}

#[test]
fn textify_decision_matches_the_provider_map() {
    let mk = |a: Option<ApiType>, k: Option<ProviderKind>| MediaPolicy { api_format: a, provider_kind: k, ..Default::default() };
    assert!(should_textify_structured_tool_results(&mk(Some(ApiType::OpenAiChat), None)));
    assert!(!should_textify_structured_tool_results(&mk(Some(ApiType::OpenAiResponses), Some(ProviderKind::Gateway))), "explicit format wins");
    assert!(!should_textify_structured_tool_results(&mk(Some(ApiType::AnthropicMessages), None)));
    assert!(should_textify_structured_tool_results(&mk(None, Some(ProviderKind::OpenaiCompatible))));
    assert!(should_textify_structured_tool_results(&mk(None, Some(ProviderKind::Gateway))));
    assert!(!should_textify_structured_tool_results(&mk(None, Some(ProviderKind::Openai))));
    assert!(!should_textify_structured_tool_results(&mk(None, Some(ProviderKind::Anthropic))));
    assert!(!should_textify_structured_tool_results(&mk(None, None)));
    assert!(tool_result_has_video(&[img(), vid()]) && !tool_result_has_video(&[img()]));
}

#[test]
fn tool_results_native_then_textified() {
    let c = vec![MediaBlock::Text("shot taken".into()), img(), pdf()];
    let p = pol(ApiType::AnthropicMessages, Some(fmt(true, true, false)));
    let (o, d) = project_tool_result(&c, false, &p, "Screenshot");
    assert!(d.is_empty());
    let ToolOutput::Native(parts) = o else { panic!() };
    assert_eq!(parts.iter().map(|x| x["type"].as_str().unwrap()).collect::<Vec<_>>(), ["text", "image", "document"]);
    // chat: text plus deferred user parts in order, intro first
    let p = pol(ApiType::OpenAiChat, Some(fmt(true, true, false)));
    let (o, d) = project_tool_result(&c, false, &p, "Screenshot");
    assert_eq!(o, ToolOutput::Text("shot taken\n\n[Attached image/png]\n\n[Attached application/pdf: spec.pdf]".into()));
    assert_eq!(d.iter().map(|x| x["type"].as_str().unwrap()).collect::<Vec<_>>(), ["text", "image", "document"]);
    assert_eq!(d[0]["text"], "Tool result media from Screenshot:");
    // errors and stripMedia never defer; error text drops media to placeholders
    let (o, d) = project_tool_result(&c, true, &p, "Screenshot");
    assert!(d.is_empty());
    assert!(matches!(o, ToolOutput::Error(t) if t.contains("[Attached image/png]")));
    let mut strip = p.clone();
    strip.strip_media = true;
    assert!(project_tool_result(&c, false, &strip, "Screenshot").1.is_empty());
    // unsupported image: omitted text in the tool text, nothing deferred
    let (o, d) = project_tool_result(&[img()], false, &pol(ApiType::OpenAiChat, Some(fmt(false, false, false))), "T");
    assert!(d.is_empty() && matches!(o, ToolOutput::Text(t) if t.contains("does not support image input")));
    // native unsupported: note part, no image
    let (o, _) = project_tool_result(&[img()], false, &pol(ApiType::AnthropicMessages, Some(fmt(false, false, false))), "T");
    let ToolOutput::Native(parts) = o else { panic!() };
    assert_eq!(parts.len(), 1);
    assert!(parts[0]["text"].as_str().unwrap().contains("image input"));
    // video forces textify even on Anthropic (and never reaches the wire)
    let (o, d) = project_tool_result(&[MediaBlock::Text("t".into()), vid(), img()], false, &pol(ApiType::AnthropicMessages, Some(fmt(true, true, true))), "Rec");
    assert!(matches!(o, ToolOutput::Text(_)));
    assert_eq!(d.iter().map(|x| x["type"].as_str().unwrap()).collect::<Vec<_>>(), ["text", "image"]);
    // bad image data natively gives the ERROR text
    let (o, _) = project_tool_result(&[MediaBlock::image("image/png", "junk")], false, &pol(ApiType::AnthropicMessages, Some(fmt(true, false, false))), "T");
    assert!(matches!(o, ToolOutput::Native(p) if p[0]["text"].as_str().unwrap().starts_with("ERROR: Image")));
}

fn call_wire() -> Vec<Value> {
    vec![
        json!({"role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Screenshot","input":{}},{"type":"tool_use","id":"t2","name":"Bash","input":{}}]}),
        json!({"role":"user","content":[
            {"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"ok"},{"type":"image","source":{"type":"base64","media_type":"image/png","data":B64PNG}}]},
            {"type":"tool_result","tool_use_id":"t2","content":"plain text stays"}]}),
        json!({"role":"assistant","content":[{"type":"text","text":"done"}]}),
    ]
}

#[test]
fn project_wire_native_leaves_anthropic_results_and_strings_alone() {
    let mut w = call_wire();
    let before = w.clone();
    assert_eq!(project_wire(&mut w, &pol(ApiType::AnthropicMessages, Some(fmt(true, false, false)))), 1);
    assert_eq!(w, before, "supported image stays native, string results untouched");
    // no media anywhere: byte-identical
    let mut plain = vec![json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"x","content":[{"type":"text","text":"a"}]}]})];
    let b2 = plain.clone();
    assert_eq!(project_wire(&mut plain, &pol(ApiType::OpenAiChat, Some(fmt(true, false, false)))), 0);
    assert_eq!(plain, b2);
}

#[test]
fn project_wire_textify_defers_media_into_one_user_message_after_the_run() {
    let mut w = call_wire();
    // add a second media result to check the single merged message with two intros
    w[1]["content"].as_array_mut().unwrap()[1] = json!({"type":"tool_result","tool_use_id":"t2","content":[{"type":"image","source":{"type":"base64","media_type":"image/png","data":B64PNG}}]});
    assert_eq!(project_wire(&mut w, &pol(ApiType::OpenAiChat, Some(fmt(true, false, false)))), 2);
    assert_eq!(w.len(), 4);
    assert_eq!(w[1]["content"][0]["content"], "ok\n\n[Attached image/png]");
    assert_eq!(w[2]["role"], "user");
    let parts = w[2]["content"].as_array().unwrap();
    assert_eq!(parts.iter().map(|p| p["type"].as_str().unwrap()).collect::<Vec<_>>(), ["text", "image", "text", "image"]);
    assert_eq!(parts[0]["text"], "Tool result media from Screenshot:");
    assert_eq!(parts[2]["text"], "Tool result media from Bash:");
    assert_eq!(w[3]["content"][0]["text"], "done");
    // is_error results are text only, nothing deferred
    let mut e = call_wire();
    e[1]["content"][0]["is_error"] = json!(true);
    project_wire(&mut e, &pol(ApiType::OpenAiChat, Some(fmt(true, false, false))));
    assert_eq!(e.len(), 3);
    assert_eq!(e[1]["content"][0]["content"], "ok\n\n[Attached image/png]");
}

#[test]
fn project_wire_gates_unsupported_media_in_native_mode() {
    let mut w = call_wire();
    project_wire(&mut w, &pol(ApiType::AnthropicMessages, Some(fmt(false, false, false))));
    let c = w[1]["content"][0]["content"].as_array().unwrap();
    assert_eq!(c.iter().map(|x| x["type"].as_str().unwrap()).collect::<Vec<_>>(), ["text", "text"]);
    assert!(c[1]["text"].as_str().unwrap().contains("does not support image input"));
}

// ---- ingestion: sniffing (A2) and capability combination (A4) ----

struct Host(Vec<u8>, &'static str);
impl MediaResolver for Host { fn resolve(&self, _: &str, _: usize) -> Result<Media, String> { Ok(Media { bytes: self.0.clone(), mime: self.1.into() }) } }
fn wire(t: &str) -> Vec<Value> { vec![json!({"role":"user","content":[{"type":"text","text":t}]})] }

#[test]
fn ingestion_sends_the_sniffed_type_and_rejects_non_images() {
    let caps = MediaCaps { image: true, pdf: true, video: false };
    // host claims jpeg, bytes are PNG: sniffed type goes out
    let mut w = wire("[Attachment (image): a.png ref=artifact://1]");
    assert_eq!(resolve_attachments(&mut w, ApiType::AnthropicMessages, caps, &Host(PNG.to_vec(), "image/jpeg")), 1);
    assert_eq!(w[0]["content"][0]["source"]["media_type"], "image/png");
    // host claims png, bytes are not an image: refused with a note
    let mut w = wire("[Attachment (image): a.png ref=artifact://1]");
    assert_eq!(resolve_attachments(&mut w, ApiType::AnthropicMessages, caps, &Host(b"hello world!".to_vec(), "image/png")), 0);
    assert!(w[0]["content"][0]["text"].as_str().unwrap().contains("unsupported file type"));
}

#[test]
fn pdf_needs_the_model_flag_and_a_first_party_host() {
    let a = ApiType::AnthropicMessages;
    assert!(caps_for_model(a, "https://api.anthropic.com", true, Some(true)).pdf);
    assert!(!caps_for_model(a, "https://api.anthropic.com", true, Some(false)).pdf);
    assert!(!caps_for_model(a, "https://api.anthropic.com", true, None).pdf, "missing flag = unsupported");
    assert!(!caps_for_model(a, "https://api.z.ai/api/anthropic", true, Some(true)).pdf, "gateway host");
    assert!(!caps_for_model(a, "https://api.openai.com/v1", true, Some(true)).video);
    let p = MediaPolicy::for_endpoint(ApiType::OpenAiChat, "https://api.openai.com/v1", true, Some(true), None);
    assert!(unsupported_kind(&pdf(), &p).is_none());
    let p = MediaPolicy::for_endpoint(ApiType::OpenAiChat, "https://openrouter.ai/api/v1", true, Some(true), None);
    assert_eq!(unsupported_kind(&pdf(), &p), Some("PDF input"));
}
