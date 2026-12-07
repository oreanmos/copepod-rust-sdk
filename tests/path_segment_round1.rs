//! Round 1 of the S7b review (decision D21 extended): filenames are validated segments (M1),
//! free-form single-segment keys are percent-encoded as ONE segment (M2), the signed-file key
//! keeps its `/` but each part is validated (M2), whitespace and non-ASCII ids reach the server
//! percent-encoded (L1), query values are encoded, not pasted (L2), and a scan of `src/` fails
//! when a `route!` interpolates a name nobody checks (guard).

use copepod_sdk::{CopepodClient, CopepodError, FeatureDefinitionPatch, ImageTransformRequest};
use serde_json::json;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn setup() -> (MockServer, CopepodClient) {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&server)
        .await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .token("tok")
        .api_key("key")
        .auto_refresh(false)
        .build()
        .unwrap();
    (server, client)
}

fn invalid<T: std::fmt::Debug>(r: &Result<T, CopepodError>) -> bool {
    matches!(r, Err(CopepodError::InvalidArgument(_)))
}

/// Path (as sent, still percent-encoded) and query pairs of every request received.
async fn sent(server: &MockServer) -> Vec<(String, Vec<(String, String)>)> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| {
            (
                r.url.path().to_string(),
                r.url
                    .query_pairs()
                    .map(|(k, v)| (k.into_owned(), v.into_owned()))
                    .collect(),
            )
        })
        .collect()
}

/// Fail with every problem listed: `expected` is the exact path of the `i`-th request.
fn check_paths(
    got: &[(String, Vec<(String, String)>)],
    expected: &[String],
    failures: &mut Vec<String>,
) {
    if got.len() != expected.len() {
        failures.push(format!(
            "expected {} request(s), got {}: {:?}",
            expected.len(),
            got.len(),
            got.iter().map(|g| g.0.clone()).collect::<Vec<_>>()
        ));
        return;
    }
    for (g, e) in got.iter().zip(expected) {
        if &g.0 != e {
            failures.push(format!("path {} != expected {}", g.0, e));
        }
    }
}

fn assert_clean(failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "{} problem(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

// ------------------------------------------------------------------------ M1: filenames

const BAD_FILENAMES: [&str; 6] = ["..", "../../../../b", "a/b", "a\\b", "%2e%2e", "a?b"];
const GOOD_FILENAME: &str = "photo_1.v2.jpg";
const FILES: &str = "/api/platform/orgs/o/apps/a/files/posts/r";
const SPACE_FILES: &str = "/api/platform/orgs/o/apps/a/files/posts/r";

#[tokio::test]
async fn m1_file_routes_refuse_hostile_filenames_and_send_nothing() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    for bad in BAD_FILENAMES {
        let r = c.download_file("o", "a", "posts", "r", bad).await;
        if !invalid(&r) {
            f.push(format!("download_file {bad:?}: {r:?}"));
        }
        let r = c
            .download_file_transformed(
                "o",
                "a",
                "posts",
                "r",
                bad,
                &ImageTransformRequest::default(),
            )
            .await;
        if !invalid(&r) {
            f.push(format!("download_file_transformed {bad:?}: {r:?}"));
        }
        let r = c.delete_file("o", "a", "posts", "r", bad).await;
        if !invalid(&r) {
            f.push(format!("delete_file {bad:?}: {r:?}"));
        }
    }
    for (path, _) in sent(&server).await {
        f.push(format!("request reached the server: {path}"));
    }
    assert_clean(f);
}

#[tokio::test]
async fn m1_space_file_routes_refuse_hostile_filenames_and_send_nothing() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    for bad in BAD_FILENAMES {
        let r = c
            .upload_file_in_space("o", "a", "posts", "s", "r", vec![1], bad, "image/jpeg")
            .await;
        if !invalid(&r) {
            f.push(format!("upload_file_in_space {bad:?}: {r:?}"));
        }
        let r = c
            .download_file_in_space("o", "a", "posts", "s", "r", bad)
            .await;
        if !invalid(&r) {
            f.push(format!("download_file_in_space {bad:?}: {r:?}"));
        }
        let r = c
            .delete_file_in_space("o", "a", "posts", "s", "r", bad)
            .await;
        if !invalid(&r) {
            f.push(format!("delete_file_in_space {bad:?}: {r:?}"));
        }
    }
    for (path, _) in sent(&server).await {
        f.push(format!("request reached the server: {path}"));
    }
    assert_clean(f);
}

#[tokio::test]
async fn m1_a_server_legal_filename_still_works() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let _ = c.download_file("o", "a", "posts", "r", GOOD_FILENAME).await;
    let _ = c.delete_file("o", "a", "posts", "r", GOOD_FILENAME).await;
    let _ = c
        .download_file_transformed(
            "o",
            "a",
            "posts",
            "r",
            GOOD_FILENAME,
            &ImageTransformRequest::default(),
        )
        .await;
    let _ = c
        .download_file_in_space("o", "a", "posts", "s", "r", GOOD_FILENAME)
        .await;
    let _ = c
        .delete_file_in_space("o", "a", "posts", "s", "r", GOOD_FILENAME)
        .await;
    let _ = c
        .upload_file_in_space(
            "o",
            "a",
            "posts",
            "s",
            "r",
            vec![1],
            GOOD_FILENAME,
            "image/jpeg",
        )
        .await;
    let got = sent(&server).await;
    if got.len() != 6 {
        f.push(format!("expected 6 requests, got {}", got.len()));
    }
    for (path, _) in &got {
        if !path.ends_with(&format!("/{GOOD_FILENAME}"))
            || !(path.starts_with(FILES) || path.starts_with(SPACE_FILES))
        {
            f.push(format!("unexpected path {path}"));
        }
    }
    assert_clean(f);
}

// ------------------------------------------------------------------------ M2: encoded keys

/// (key, the segment the server must receive)
const KEYS: [(&str, &str); 9] = [
    ("a/b", "a%2Fb"),
    ("100%", "100%25"),
    ("a\\b", "a%5Cb"),
    ("a?b", "a%3Fb"),
    ("a#b", "a%23b"),
    ("a b", "a%20b"),
    ("café", "caf%C3%A9"),
    ("%2e%2e", "%252e%252e"),
    ("../../b", "..%2F..%2Fb"),
];
const REFUSED_KEYS: [&str; 3] = ["", ".", ".."];

#[tokio::test]
async fn m2_cache_key_is_one_encoded_segment() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let mut expected = Vec::new();
    for (key, enc) in KEYS {
        let _ = c.get_cache_entry("o", "a", key).await;
        let _ = c.set_cache_entry("o", "a", key, &json!({"v": 1})).await;
        let _ = c.delete_cache_entry("o", "a", key).await;
        for _ in 0..3 {
            expected.push(format!("/api/platform/orgs/o/apps/a/cache/{enc}"));
        }
    }
    check_paths(&sent(&server).await, &expected, &mut f);
    assert_clean(f);
}

#[tokio::test]
async fn m2_cache_key_empty_dot_and_dotdot_are_refused() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    for key in REFUSED_KEYS {
        let r = c.get_cache_entry("o", "a", key).await;
        if !invalid(&r) {
            f.push(format!("get_cache_entry {key:?}: {r:?}"));
        }
        let r = c.set_cache_entry("o", "a", key, &json!({})).await;
        if !invalid(&r) {
            f.push(format!("set_cache_entry {key:?}: {r:?}"));
        }
        let r = c.delete_cache_entry("o", "a", key).await;
        if !invalid(&r) {
            f.push(format!("delete_cache_entry {key:?}: {r:?}"));
        }
    }
    for (path, _) in sent(&server).await {
        f.push(format!("request reached the server: {path}"));
    }
    assert_clean(f);
}

#[tokio::test]
async fn m2_cache_key_with_a_prefix_and_colons_still_reaches_the_cache_route() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let _ = c.delete_cache_entry("o", "a", "session:../../../b").await;
    for (path, _) in sent(&server).await {
        if !path.starts_with("/api/platform/orgs/o/apps/a/cache/") || path.matches('/').count() != 8
        {
            f.push(format!(
                "left the cache route or split into segments: {path}"
            ));
        }
    }
    if sent(&server).await.is_empty() {
        f.push("nothing sent".into());
    }
    assert_clean(f);
}

#[tokio::test]
async fn m2_feature_keys_are_one_encoded_segment() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let mut expected = Vec::new();
    for (key, enc) in KEYS {
        let _ = c.delete_feature_definition("o", "a", key).await;
        expected.push(format!("/api/platform/orgs/o/apps/a/features/{enc}"));
        let _ = c
            .patch_feature_definition("o", "a", key, &FeatureDefinitionPatch::default())
            .await;
        expected.push(format!("/api/platform/orgs/o/apps/a/features/{enc}"));
        let _ = c.cancel_subscription_addon("o", "a", key).await;
        expected.push(format!(
            "/api/platform/orgs/o/apps/a/subscription/addons/{enc}"
        ));
    }
    check_paths(&sent(&server).await, &expected, &mut f);
    assert_clean(f);
}

#[tokio::test]
async fn m2_feature_keys_empty_dot_and_dotdot_are_refused() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    for key in REFUSED_KEYS {
        let r = c.delete_feature_definition("o", "a", key).await;
        if !invalid(&r) {
            f.push(format!("delete_feature_definition {key:?}: {r:?}"));
        }
        let r = c
            .patch_feature_definition("o", "a", key, &FeatureDefinitionPatch::default())
            .await;
        if !invalid(&r) {
            f.push(format!("patch_feature_definition {key:?}: {r:?}"));
        }
        let r = c.cancel_subscription_addon("o", "a", key).await;
        if !invalid(&r) {
            f.push(format!("cancel_subscription_addon {key:?}: {r:?}"));
        }
    }
    for (path, _) in sent(&server).await {
        f.push(format!("request reached the server: {path}"));
    }
    assert_clean(f);
}

#[tokio::test]
async fn m2_env_var_key_is_one_encoded_segment() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let mut expected = Vec::new();
    for (key, enc) in KEYS {
        let _ = c.delete_deployment_env_var("o", "d", key).await;
        expected.push(format!("/api/platform/orgs/o/deployments/d/env/{enc}"));
    }
    check_paths(&sent(&server).await, &expected, &mut f);
    for key in REFUSED_KEYS {
        let r = c.delete_deployment_env_var("o", "d", key).await;
        if !invalid(&r) {
            f.push(format!("delete_deployment_env_var {key:?}: {r:?}"));
        }
    }
    assert_eq!(
        sent(&server).await.len(),
        KEYS.len(),
        "refused keys must send nothing"
    );
    assert_clean(f);
}

#[tokio::test]
async fn m2_signed_file_key_validates_each_part_and_keeps_its_slashes() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    for bad in [
        "../x",
        "a/../b",
        "a/./b",
        "a//b",
        "/a",
        "a/",
        "a\\b",
        "%2e%2e/x",
        "a/b?c",
        "",
        "..",
        "../../../../orgs/o/apps/b",
    ] {
        let r = c.get_signed_file("a", bad).await;
        if !invalid(&r) {
            f.push(format!("get_signed_file {bad:?}: {r:?}"));
        }
    }
    for (path, _) in sent(&server).await {
        f.push(format!("request reached the server: {path}"));
    }
    assert_clean(f);

    let (server, c) = setup().await;
    let mut f = Vec::new();
    let _ = c.get_signed_file("a", "dir/file.txt").await;
    let _ = c
        .get_signed_file("a", "app/posts/rec1/photo_1.v2.jpg")
        .await;
    check_paths(
        &sent(&server).await,
        &[
            "/api/platform/apps/a/files/signed/dir/file.txt".to_string(),
            "/api/platform/apps/a/files/signed/app/posts/rec1/photo_1.v2.jpg".to_string(),
        ],
        &mut f,
    );
    assert_clean(f);
}

// ------------------------------------------------------------------------ L1: lenient ids

#[tokio::test]
async fn l1_spaces_and_non_ascii_ids_reach_the_server_percent_encoded() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let _ = c.records("o", "a", "posts").get_one("my note").await;
    let _ = c.records("o", "a", "posts").get_one("café").await;
    let _ = c.records("o", "a", "résumés").list().await;
    let _ = c.delete_record("o", "a", "posts", "my note").await;
    let _ = c.update_record("o", "a", "posts", "café", &json!({})).await;
    check_paths(
        &sent(&server).await,
        &[
            "/api/platform/orgs/o/apps/a/records/posts/my%20note".to_string(),
            "/api/platform/orgs/o/apps/a/records/posts/caf%C3%A9".to_string(),
            "/api/platform/orgs/o/apps/a/records/r%C3%A9sum%C3%A9s".to_string(),
            "/api/platform/orgs/o/apps/a/records/posts/my%20note".to_string(),
            "/api/platform/orgs/o/apps/a/records/posts/caf%C3%A9".to_string(),
        ],
        &mut f,
    );
    assert_clean(f);
}

#[tokio::test]
async fn l1_control_characters_are_still_refused() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    for bad in ["a\tb", "a\nb", "a\rb", "a\u{0}b", "a\u{7f}b"] {
        let r = c.records("o", "a", "posts").get_one(bad).await;
        if !invalid(&r) {
            f.push(format!("get_one {bad:?}: {r:?}"));
        }
        let r = c.delete_record("o", "a", bad, "r").await;
        if !invalid(&r) {
            f.push(format!("delete_record collection {bad:?}: {r:?}"));
        }
    }
    for (path, _) in sent(&server).await {
        f.push(format!("request reached the server: {path}"));
    }
    assert_clean(f);
}

#[tokio::test]
async fn l1_space_ids_stay_strict_because_they_go_into_a_header() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    for bad in ["my space", "café", "sp\tx", " "] {
        let r = c.get_space("o", "a", bad).await;
        if !invalid(&r) {
            f.push(format!("get_space {bad:?}: {r:?}"));
        }
        let r = c.delete_space("o", "a", bad).await;
        if !invalid(&r) {
            f.push(format!("delete_space {bad:?}: {r:?}"));
        }
        let r = c.list_space_members("o", "a", bad).await;
        if !invalid(&r) {
            f.push(format!("list_space_members {bad:?}: {r:?}"));
        }
        let r = c
            .create_record_in_space("o", "a", "posts", bad, &json!({}))
            .await;
        if !invalid(&r) {
            f.push(format!("create_record_in_space {bad:?}: {r:?}"));
        }
    }
    for (path, _) in sent(&server).await {
        f.push(format!("request reached the server: {path}"));
    }
    assert_clean(f);
}

// ------------------------------------------------------------------------ L2: query values

fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[tokio::test]
async fn l2_subject_ids_are_encoded_query_values() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let _ = c
        .list_feature_grants("o", "a", "user", "u1&subject_type=org")
        .await;
    let _ = c
        .resolve_features("o", "a", "user", "u1&subject_type=org")
        .await;
    let _ = c.list_feature_grants("o", "a", "user", "a+b c").await;
    let _ = c.resolve_features("o", "a", "us&er=1", "u1").await;
    let got = sent(&server).await;
    let want = [
        pairs(&[
            ("subject_type", "user"),
            ("subject_id", "u1&subject_type=org"),
        ]),
        pairs(&[
            ("subject_type", "user"),
            ("subject_id", "u1&subject_type=org"),
        ]),
        pairs(&[("subject_type", "user"), ("subject_id", "a+b c")]),
        pairs(&[("subject_type", "us&er=1"), ("subject_id", "u1")]),
    ];
    if got.len() != want.len() {
        f.push(format!("expected 4 requests, got {}", got.len()));
    }
    for (g, w) in got.iter().zip(want.iter()) {
        let mut a = g.1.clone();
        let mut b = w.clone();
        a.sort();
        b.sort();
        if a != b {
            f.push(format!("query {:?} != {:?} (path {})", g.1, w, g.0));
        }
    }
    assert_clean(f);
}

#[tokio::test]
async fn l2_target_plan_is_an_encoded_query_value() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let _ = c
        .preview_app_user_plan_change("o", "a", "users", "pro&x=1")
        .await;
    let got = sent(&server).await;
    if got.len() != 1 || got[0].1 != pairs(&[("target_plan", "pro&x=1")]) {
        f.push(format!("received {got:?}"));
    }
    assert_clean(f);
}

#[tokio::test]
async fn l2_addon_plan_id_is_an_encoded_query_value() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let _ = c.list_app_addons("o", "a", Some("p&q=1 x")).await;
    let got = sent(&server).await;
    if got.len() != 1 || got[0].1 != pairs(&[("plan_id", "p&q=1 x")]) {
        f.push(format!("received {got:?}"));
    }
    assert_clean(f);
}

#[tokio::test]
async fn l2_oauth_code_and_state_are_encoded_query_values() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    // Real codes hold `/`, `+` and `=`; a value must not add or end a parameter.
    let _ = c.oauth_callback("github", "ab/cd+e=f&g=h", "s=1&t").await;
    let got = sent(&server).await;
    if got.len() != 1 {
        f.push(format!("expected 1 request, got {got:?}"));
    } else {
        if got[0].0 != "/api/platform/auth/oauth/github/callback" {
            f.push(format!("path {}", got[0].0));
        }
        if got[0].1 != pairs(&[("code", "ab/cd+e=f&g=h"), ("state", "s=1&t")]) {
            f.push(format!("query {:?}", got[0].1));
        }
    }
    assert_clean(f);
}

// ------------------------------------------------------------------------ guard: route! scan

/// Names a `route!` may interpolate without checking: constants and numbers, not caller text.
const APPROVED_INLINE: [&str; 6] = ["route", "verb", "query", "tail", "node_id", "seg"];

/// Split `s` at top-level `sep` (outside brackets and string literals).
fn split_top(s: &str, sep: char) -> Vec<String> {
    let (mut out, mut cur, mut depth, mut in_str, mut esc) =
        (Vec::new(), String::new(), 0i32, false, false);
    for ch in s.chars() {
        if in_str {
            cur.push(ch);
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_str = true;
                cur.push(ch);
            }
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(ch);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                cur.push(ch);
            }
            c if c == sep && depth == 0 => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// Every `route!(...)` body in `text`: (line, inner text).
fn route_calls(text: &str) -> Vec<(usize, String)> {
    let mut calls = Vec::new();
    let mut from = 0;
    while let Some(i) = text[from..].find("route!(") {
        let start = from + i + "route!(".len();
        let (mut depth, mut in_str, mut esc, mut end) = (1i32, false, false, start);
        for (off, ch) in text[start..].char_indices() {
            end = start + off;
            if in_str {
                if esc {
                    esc = false;
                } else if ch == '\\' {
                    esc = true;
                } else if ch == '"' {
                    in_str = false;
                }
                continue;
            }
            match ch {
                '"' => in_str = true,
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
        }
        calls.push((
            text[..from + i].matches('\n').count() + 1,
            text[start..end].to_string(),
        ));
        from = end;
    }
    calls
}

fn placeholders(fmt: &str) -> Vec<String> {
    let fmt = fmt.replace("{{", "").replace("}}", "");
    let mut out = Vec::new();
    let mut rest = fmt.as_str();
    while let Some(i) = rest.find('{') {
        let after = &rest[i + 1..];
        let j = after.find('}').unwrap_or(after.len());
        out.push(after[..j].split(':').next().unwrap_or("").to_string());
        rest = &after[(j + 1).min(after.len())..];
    }
    out
}

fn rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// A `route!` checks every identifier listed before the `;`. Anything else in the format string
/// must be (a) a `name = helper(...)` extra, which has to be a call (a trusted base or
/// `encode_segment`), never a bare variable, or (b) an approved constant. A caller id that is
/// only captured inline, or passed as `name = value`, is how filenames and keys slipped past.
#[test]
fn guard_every_route_placeholder_is_checked_encoded_or_approved() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rs_files(&src, &mut files);
    let mut problems = Vec::new();
    let mut scanned = 0;
    for file in files {
        if file.ends_with("api/path.rs") {
            continue; // the macro itself and its doc example
        }
        let text = std::fs::read_to_string(&file).unwrap();
        for (line, body) in route_calls(&text) {
            scanned += 1;
            let at = format!("{}:{line}", file.strip_prefix(&src).unwrap().display());
            let parts = split_top(&body, ';');
            let head = split_top(&parts[0], ',');
            let fmt = head[0].trim().trim_matches('"').to_string();
            let ids: Vec<String> = head[1..]
                .iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let mut extras: Vec<(String, String)> = Vec::new();
            if let Some(tail) = parts.get(1) {
                for e in split_top(tail, ',') {
                    if let Some((n, v)) = e.split_once('=') {
                        extras.push((n.trim().to_string(), v.trim().to_string()));
                    }
                }
            }
            for (n, v) in &extras {
                if !v.contains('(') {
                    problems.push(format!(
                        "{at}: `{n} = {v}` is a bare value, not a checked or encoded helper call"
                    ));
                }
            }
            for p in placeholders(&fmt) {
                let known = ids.contains(&p)
                    || extras.iter().any(|(n, _)| *n == p)
                    || APPROVED_INLINE.contains(&p.as_str());
                if !known {
                    problems.push(format!("{at}: `{{{p}}}` is interpolated unchecked"));
                }
            }
        }
    }
    assert!(
        scanned > 100,
        "the scan found only {scanned} route! calls: is it reading src/?"
    );
    assert!(
        problems.is_empty(),
        "{} problem(s):\n{}",
        problems.len(),
        problems.join("\n")
    );
}
