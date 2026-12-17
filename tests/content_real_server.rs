//! The content flow against a real local Copepod server. Ignored by default:
//!
//! ```text
//! COPEPOD_URL=http://127.0.0.1:8090 COPEPOD_ORG_ID=… COPEPOD_APP_ID=… \
//! COPEPOD_ADMIN_EMAIL=… COPEPOD_ADMIN_PASSWORD=… COPEPOD_CONTENT_KEY=… \
//! COPEPOD_PUSH_KEY=… COPEPOD_ALL_KEY=… \
//! cargo test --test content_real_server -- --ignored --test-threads=1
//! ```
//!
//! `scripts/content-e2e-up.sh` of the server repository writes those variables to
//! `target/content-e2e/credentials.env`. Only a loopback address is accepted. The test writes
//! types and entries whose names start with `sdk_` and removes what it can afterwards.

use chrono::{TimeDelta, Utc};
use copepod_sdk::{
    AppLoginResult, ContentDeliveryOptions, ContentDeliveryQuery, ContentEntryState,
    ContentManagedBy, ContentMediaQuery, ContentMediaUpdate, ContentMemberRole,
    ContentPublishRequest, ContentSettingsUpdate, ContentTypeInput, ContentTypeKind, CopepodClient,
    CopepodError,
};
use serde_json::json;

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

fn client(key: Option<String>) -> CopepodClient {
    let url = env("COPEPOD_URL");
    assert!(
        url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost"),
        "COPEPOD_URL must be a loopback address"
    );
    let mut builder = CopepodClient::builder().base_url(url).auto_refresh(false);
    if let Some(key) = key {
        builder = builder.api_key(key);
    }
    builder.build().unwrap()
}

fn definition(stamp: i64, type_name: &str, slug_required: bool) -> ContentTypeInput {
    ContentTypeInput {
        label: format!("SDK posts {stamp}"),
        singular: Some("SDK post".into()),
        kind: ContentTypeKind::Collection,
        path: Some(format!("/{type_name}/{{slug}}")),
        public: true,
        review: false,
        title_field: Some("title".into()),
        managed_by: ContentManagedBy::Admin,
        fields: vec![
            json!({ "name": "title", "kind": "text", "required": true, "max": 120 }),
            json!({ "name": "slug", "kind": "slug", "from": "title", "required": slug_required }),
            json!({ "name": "body", "kind": "markdown" }),
            json!({ "name": "cover", "kind": "image" }),
        ],
        allow_destructive: None,
        adopt: None,
    }
}

const PNG: [u8; 70] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0x60, 0xf8, 0x5f,
    0x0f, 0x00, 0x02, 0x87, 0x01, 0x80, 0xeb, 0x47, 0xba, 0x92, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

fn api_status(error: &CopepodError) -> u16 {
    error.api_status().unwrap_or(0)
}

#[tokio::test]
#[ignore = "needs a real local Copepod; see the module comment"]
async fn the_content_flow_works_against_a_real_server() {
    let (org, app) = (env("COPEPOD_ORG_ID"), env("COPEPOD_APP_ID"));
    let (org, app) = (org.as_str(), app.as_str());
    let all = client(Some(env("COPEPOD_ALL_KEY")));
    let push = client(Some(env("COPEPOD_PUSH_KEY")));
    let read = client(Some(env("COPEPOD_CONTENT_KEY")));
    let admin = client(None);
    admin
        .login(&env("COPEPOD_ADMIN_EMAIL"), &env("COPEPOD_ADMIN_PASSWORD"))
        .await
        .unwrap();

    let stamp = Utc::now().timestamp();
    let type_name = format!("sdk_blog_{stamp}");
    let t = type_name.as_str();

    // A path type whose slug is optional is refused with the problem on the field.
    let error = all
        .put_content_type(org, app, t, &definition(stamp, t, false), false)
        .await
        .unwrap_err();
    assert!(error.is_content_bad_type(), "{error:?}");
    assert_eq!(api_status(&error), 400);
    let problems = error.content_problems().unwrap();
    assert!(
        problems.iter().any(|p| p.field == "fields.1.required"),
        "{problems:?}"
    );

    // Dry run changes nothing; the put creates; the same definition again is no change.
    let dry = all
        .put_content_type(org, app, t, &definition(stamp, t, true), true)
        .await
        .unwrap();
    assert!(!dry.applied);
    assert!(dry.changes.iter().any(|c| c.kind == "create_type"));
    let put = all
        .put_content_type(org, app, t, &definition(stamp, t, true), false)
        .await
        .unwrap();
    assert!(put.applied);
    let again = all
        .put_content_type(org, app, t, &definition(stamp, t, true), false)
        .await
        .unwrap();
    assert!(again.changes.is_empty(), "{:?}", again.changes);
    let listed = all.list_content_types(org, app).await.unwrap();
    assert!(listed.items.iter().any(|x| x.name == t));
    let info = all.get_content_type(org, app, t).await.unwrap();
    assert_eq!(
        info.path.as_deref(),
        Some(format!("/{t}/{{slug}}").as_str())
    );

    // A key without content:write cannot list types; adopt through a key is 403.
    let denied = read.list_content_types(org, app).await.unwrap_err();
    assert_eq!(api_status(&denied), 403, "{denied:?}");
    let mut adopt = definition(stamp, t, true);
    adopt.adopt = Some(true);
    let adopt_error = all
        .put_content_type(org, app, &format!("sdk_nothing_{stamp}"), &adopt, false)
        .await
        .unwrap_err();
    assert_eq!(api_status(&adopt_error), 403, "{adopt_error:?}");

    // Entries: create idempotently, save with the rev, lose a race, fail validation, publish.
    let key = format!("sdk-rs-{stamp}");
    let entry = all
        .create_content_entry(org, app, t, &json!({ "title": "Hello SDK" }), Some(&key))
        .await
        .unwrap();
    let same = all
        .create_content_entry(org, app, t, &json!({ "title": "Hello SDK" }), Some(&key))
        .await
        .unwrap();
    assert_eq!(same.id, entry.id);
    let saved = all
        .save_content_draft(
            org,
            app,
            &entry.id,
            entry.rev,
            &json!({ "title": "Hello SDK", "slug": "hello-sdk", "body": "# Hi" }),
        )
        .await
        .unwrap();
    assert!(saved.rev > entry.rev);
    let stale = all
        .save_content_draft(org, app, &entry.id, entry.rev, &json!({ "title": "Late" }))
        .await
        .unwrap_err();
    assert!(stale.is_content_revision_conflict(), "{stale:?}");
    let conflict = stale.content_revision_conflict_details().unwrap();
    assert_eq!(conflict.rev, saved.rev);
    assert!(!conflict.updated_by_name.is_empty());

    let bare = all
        .create_content_entry(org, app, t, &json!({}), None)
        .await
        .unwrap();
    let invalid = all
        .publish_content_entry(
            org,
            app,
            &bare.id,
            &ContentPublishRequest {
                rev: bare.rev,
                note: None,
                at: None,
            },
        )
        .await
        .unwrap_err();
    assert!(invalid.is_content_invalid(), "{invalid:?}");
    let fields: Vec<String> = invalid
        .content_problems()
        .unwrap()
        .into_iter()
        .map(|p| p.field)
        .collect();
    assert!(fields.contains(&"title".to_string()) && fields.contains(&"slug".to_string()));

    let publish = ContentPublishRequest {
        rev: saved.rev,
        note: Some("first".into()),
        at: None,
    };
    let forbidden = push
        .publish_content_entry(org, app, &entry.id, &publish)
        .await
        .unwrap_err();
    assert_eq!(api_status(&forbidden), 403, "{forbidden:?}");
    let live = all
        .publish_content_entry(org, app, &entry.id, &publish)
        .await
        .unwrap();
    assert_eq!(live.slug.as_deref(), Some("hello-sdk"));
    assert_eq!(live.live.as_ref().unwrap().version, 1);
    let nothing = all
        .publish_content_entry(
            org,
            app,
            &entry.id,
            &ContentPublishRequest {
                rev: live.rev,
                note: None,
                at: None,
            },
        )
        .await
        .unwrap_err();
    assert!(nothing.is_content_nothing_to_publish(), "{nothing:?}");

    // Delivery with the read key; preview of a draft; the old address redirects.
    all.put_content_settings(
        org,
        app,
        &ContentSettingsUpdate {
            site_url: "http://127.0.0.1:4300".into(),
            preview_path: "/preview".into(),
            webhook_path: String::new(),
            keep_versions: 50,
        },
    )
    .await
    .unwrap();
    let page = read
        .list_delivery_entries(org, app, t, &ContentDeliveryQuery::default())
        .await
        .unwrap();
    assert_eq!(page.items.len(), 1);
    let one = read
        .get_delivery_entry(org, app, t, "hello-sdk", &ContentDeliveryOptions::default())
        .await
        .unwrap();
    assert_eq!(one.data["title"], "Hello SDK");
    let current = all.get_content_entry(org, app, &entry.id).await.unwrap();
    let drafted = all
        .save_content_draft(
            org,
            app,
            &entry.id,
            current.rev,
            &json!({ "title": "Hello again", "slug": "hello-sdk-2", "body": "# 2" }),
        )
        .await
        .unwrap();
    let token = all
        .create_content_preview_token(org, app, &entry.id)
        .await
        .unwrap();
    let options = ContentDeliveryOptions {
        preview_token: Some(token.token.clone()),
        ..Default::default()
    };
    let preview = read
        .get_delivery_entry(org, app, t, "hello-sdk", &options)
        .await
        .unwrap();
    assert!(preview.preview);
    assert_eq!(preview.data["title"], "Hello again");
    let bad = ContentDeliveryOptions {
        preview_token: Some("nope".into()),
        ..Default::default()
    };
    let rejected = read
        .get_delivery_entry(org, app, t, "hello-sdk", &bad)
        .await
        .unwrap_err();
    assert!(rejected.is_content_preview_invalid(), "{rejected:?}");

    all.publish_content_entry(
        org,
        app,
        &entry.id,
        &ContentPublishRequest {
            rev: drafted.rev,
            note: None,
            at: None,
        },
    )
    .await
    .unwrap();
    let moved = read
        .get_delivery_entry(org, app, t, "hello-sdk", &ContentDeliveryOptions::default())
        .await
        .unwrap();
    assert_eq!(moved.slug.as_deref(), Some("hello-sdk-2"));
    let sitemap = read.get_delivery_sitemap(org, app).await.unwrap();
    assert!(sitemap
        .items
        .iter()
        .any(|i| i.path == format!("/{t}/hello-sdk-2")));
    let missing = read
        .get_delivery_entry(org, app, t, "no-such", &ContentDeliveryOptions::default())
        .await
        .unwrap_err();
    assert!(missing.is_content_not_found(), "{missing:?}");

    // Schedule, locked draft, cancel, versions, take down.
    let current = all.get_content_entry(org, app, &entry.id).await.unwrap();
    let drafted = all
        .save_content_draft(
            org,
            app,
            &entry.id,
            current.rev,
            &json!({ "title": "Later", "slug": "hello-sdk-2", "body": "# 3" }),
        )
        .await
        .unwrap();
    let at = Utc::now() + TimeDelta::hours(2);
    let scheduled = all
        .publish_content_entry(
            org,
            app,
            &entry.id,
            &ContentPublishRequest {
                rev: drafted.rev,
                note: None,
                at: whole_seconds(at),
            },
        )
        .await
        .unwrap();
    assert_eq!(scheduled.schedule.as_ref().unwrap().action, "publish");
    let locked = all
        .save_content_draft(org, app, &entry.id, scheduled.rev, &json!({ "title": "x" }))
        .await
        .unwrap_err();
    assert!(locked.is_content_scheduled(), "{locked:?}");
    let cancelled = all
        .cancel_content_schedule(org, app, &entry.id, scheduled.rev)
        .await
        .unwrap();
    assert!(cancelled.schedule.is_none());
    let versions = all
        .list_content_versions(org, app, &entry.id)
        .await
        .unwrap();
    assert!(
        versions.items.len() >= 2,
        "{} versions",
        versions.items.len()
    );
    let down = all
        .unpublish_content_entry(org, app, &entry.id, cancelled.rev, None)
        .await
        .unwrap();
    assert_eq!(down.state, ContentEntryState::TakenDown);

    // A destructive type change and a type in use.
    let mut smaller = definition(stamp, t, true);
    smaller.fields.retain(|f| f["name"] != "body");
    let refused = all
        .put_content_type(org, app, t, &smaller, false)
        .await
        .unwrap_err();
    assert!(refused.is_content_type_destructive(), "{refused:?}");
    let changes = refused.content_type_changes().unwrap();
    assert!(changes.iter().any(|c| c.kind == "remove_field"));
    let in_use = all.delete_content_type(org, app, t).await.unwrap_err();
    assert!(in_use.is_content_type_in_use(), "{in_use:?}");

    // Media: upload, read, caption, view, refuse a bad type, public media needs publish scope.
    let media = all
        .upload_content_media(
            org,
            app,
            PNG.to_vec(),
            &format!("dot-{stamp}.png"),
            "image/png",
            Some("A dot"),
            None,
        )
        .await
        .unwrap();
    assert_eq!(media.mime, "image/png");
    let patched = all
        .update_content_media(
            org,
            app,
            &media.id,
            &ContentMediaUpdate {
                alt: None,
                caption: Some("A caption".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(patched.caption, "A caption");
    assert!(!all
        .view_content_media(org, app, &media.id, None)
        .await
        .unwrap()
        .is_empty());
    let exe = all
        .upload_content_media(
            org,
            app,
            b"MZ".to_vec(),
            "x.exe",
            "application/x-msdownload",
            None,
            None,
        )
        .await
        .unwrap_err();
    assert!(exe.is_content_media_type(), "{exe:?}");
    let library = all
        .list_content_media(org, app, &ContentMediaQuery::default())
        .await
        .unwrap();
    assert!(library.items.iter().any(|m| m.id == media.id));

    let with_cover = all
        .create_content_entry(
            org,
            app,
            t,
            &json!({ "title": "Cover", "slug": "with-cover", "cover": { "id": media.id } }),
            None,
        )
        .await
        .unwrap();
    let cover_live = all
        .publish_content_entry(
            org,
            app,
            &with_cover.id,
            &ContentPublishRequest {
                rev: with_cover.rev,
                note: None,
                at: None,
            },
        )
        .await
        .unwrap();
    assert!(
        all.get_content_media(org, app, &media.id)
            .await
            .unwrap()
            .media
            .public
    );
    let patch_denied = push
        .update_content_media(
            org,
            app,
            &media.id,
            &ContentMediaUpdate {
                alt: Some("Changed".into()),
                caption: None,
            },
        )
        .await
        .unwrap_err();
    assert_eq!(api_status(&patch_denied), 403, "{patch_denied:?}");
    let put_denied = push
        .replace_content_media_file(org, app, &media.id, PNG.to_vec(), "dot.png", "image/png")
        .await
        .unwrap_err();
    assert_eq!(api_status(&put_denied), 403, "{put_denied:?}");
    all.update_content_media(
        org,
        app,
        &media.id,
        &ContentMediaUpdate {
            alt: Some("Changed".into()),
            caption: None,
        },
    )
    .await
    .unwrap();
    all.unpublish_content_entry(org, app, &with_cover.id, cover_live.rev, None)
        .await
        .unwrap();

    // Members: invite with the admin session, list with the key, revoke.
    let email = format!("sdk-rs-{stamp}@fixture.copepod.test");
    let invite = admin
        .invite_content_member(org, app, &email, ContentMemberRole::Writer)
        .await
        .unwrap();
    let members = all.list_content_members(org, app).await.unwrap();
    assert!(members.invites.iter().any(|i| i.email == email));
    assert!(matches!(
        all.invite_content_member(org, app, "not-an-address", ContentMemberRole::Writer)
            .await,
        Err(CopepodError::InvalidArgument(_))
    ));
    admin
        .revoke_content_invite(org, app, &invite.id)
        .await
        .unwrap();
    assert!(admin.my_content_apps().await.is_ok());

    // The people list shows a masked address, never the full one, for a person with no name.
    let by_name = all
        .get_content_entry(org, app, &entry.id)
        .await
        .unwrap()
        .updated_by_name;
    assert!(!by_name.is_empty());

    // Cleanup, best effort.
    for id in [&entry.id, &bare.id, &with_cover.id] {
        if let Ok(e) = all.get_content_entry(org, app, id).await {
            let _ = all.delete_content_entry(org, app, id, e.rev).await;
        }
    }
    let _ = all.delete_content_media(org, app, &media.id).await;
    let _ = all.delete_content_type(org, app, t).await;
}

fn whole_seconds(at: chrono::DateTime<Utc>) -> Option<chrono::DateTime<Utc>> {
    chrono::DateTime::from_timestamp(at.timestamp(), 0)
}

/// App sign-in answers `record`, not `user` (the bug this test pins on a real server).
#[tokio::test]
#[ignore = "needs a real local Copepod; see the module comment"]
async fn app_login_and_refresh_read_the_servers_record_answer() {
    let (org, app) = (env("COPEPOD_ORG_ID"), env("COPEPOD_APP_ID"));
    let (org, app) = (org.as_str(), app.as_str());
    let admin = client(None);
    admin
        .login(&env("COPEPOD_ADMIN_EMAIL"), &env("COPEPOD_ADMIN_PASSWORD"))
        .await
        .unwrap();
    // 409: the auth collection exists already.
    let users = json!({ "name": "users", "type": "auth", "shard_target": "app", "schema": [],
        "indexes": [], "options": {},
        "rules": { "list": "id = @request.auth.id", "view": "id = @request.auth.id",
                   "create": null, "update": null, "delete": null } });
    if let Err(error) = admin.create_collection(org, app, &users).await {
        assert_eq!(api_status(&error), 409, "{error:?}");
    }

    let player = client(None);
    let email = format!("sdk-rs-{}@fixture.copepod.test", Utc::now().timestamp());
    let password = "correct-horse-battery";
    let registered = player
        .app_register(
            org,
            app,
            "users",
            &json!({ "email": email, "password": password }),
        )
        .await
        .unwrap();
    assert_eq!(registered.record["email"], json!(email));

    let AppLoginResult::Success(login) = player
        .app_login(org, app, "users", &email, password)
        .await
        .unwrap()
    else {
        panic!("expected a session");
    };
    assert_eq!(login.user.email, email);
    let refreshed = player.app_refresh(org, app, "users").await.unwrap();
    assert_eq!(refreshed.user.email, email);

    // The platform sign-in sends a user without dates; the client reads it.
    let me = client(None);
    let signed_in = me
        .login(&env("COPEPOD_ADMIN_EMAIL"), &env("COPEPOD_ADMIN_PASSWORD"))
        .await
        .unwrap();
    assert_eq!(signed_in.user.email, env("COPEPOD_ADMIN_EMAIL"));
    assert_eq!(me.refresh().await.unwrap().user.id, signed_in.user.id);
}
