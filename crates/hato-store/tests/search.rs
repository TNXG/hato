#![forbid(unsafe_code)]
mod common;

use common::{list_ids, fixture_store};
use hato_domain::{FilterTab, FolderId, MessageId, TagId};
use hato_store::MailStore;

fn search_ids(store: &MailStore, query: &str) -> Vec<String> {
    store
        .list_messages(None, None, FilterTab::All, query)
        .expect("search")
        .into_iter()
        .map(|m| m.id.0)
        .collect()
}

fn ids_for(store: &MailStore, folder: Option<&FolderId>, tab: FilterTab) -> Vec<String> {
    list_ids(store, folder, tab)
}

#[test]
fn fts_finds_design_emails_in_english_and_chinese() {
    let store = fixture_store();

    let github = search_ids(&store, "GitHub");
    assert!(github.contains(&"m-github-prs".to_owned()));

    let openssl = search_ids(&store, "openssl");
    assert_eq!(openssl, vec!["m-arch-security".to_owned()]);
    assert_eq!(
        search_ids(&store, "CVE-2026-42117"),
        vec!["m-arch-security".to_owned()]
    );

    let invoice = search_ids(&store, "invoice");
    assert!(invoice.contains(&"m-fastmail-invoice".to_owned()));

    let qresync = search_ids(&store, "QRESYNC");
    for expected in [
        "m-rust-wg-agenda",
        "m-rust-wg-notes",
        "m-sent-rust-wg-reply",
    ] {
        assert!(qresync.contains(&expected.to_owned()), "missing {expected}");
    }
    assert!(!qresync.contains(&"m-zhou-exhibition".to_owned()));

    let zhixia = search_ids(&store, "林知夏");
    assert!(zhixia.contains(&"m-sent-rust-wg-reply".to_owned()));
    assert!(zhixia.contains(&"m-zhou-exhibition".to_owned()));

    let mingxuan = search_ids(&store, "周明轩");
    assert_eq!(mingxuan.len(), 2);
    assert!(mingxuan.contains(&"m-zhou-exhibition".to_owned()));
    assert!(mingxuan.contains(&"m-zhou-ticket".to_owned()));

    let exhibition = search_ids(&store, "宋代书画");
    assert_eq!(exhibition, vec!["m-zhou-exhibition".to_owned()]);
}

#[test]
fn short_queries_and_wildcards_fall_back_safely() {
    let store = fixture_store();

    let wg = search_ids(&store, "WG");
    assert!(wg.contains(&"m-rust-wg-notes".to_owned()));
    assert!(wg.contains(&"m-sent-rust-wg-reply".to_owned()));

    let exhibition = search_ids(&store, "展");
    assert!(exhibition.contains(&"m-zhou-exhibition".to_owned()));
    assert!(exhibition.contains(&"m-zhou-ticket".to_owned()));

    let ming = search_ids(&store, "周明");
    assert_eq!(ming.len(), 2);

    assert!(search_ids(&store, "%").is_empty());
    let underscore = search_ids(&store, "_");
    assert!(underscore.contains(&"m-rust-wg-notes".to_owned()));
}

#[test]
fn fts_queries_with_syntax_characters_never_error() {
    let store = fixture_store();
    for query in [
        "\"",
        "\"github\"",
        "github\"",
        "AND OR NOT",
        "*",
        "foo bar baz",
        "   ",
    ] {
        let result = store.list_messages(None, None, FilterTab::All, query);
        assert!(result.is_ok(), "query {query:?} failed: {result:?}");
    }
    let phrased = search_ids(&store, "GitHub Notifications");
    assert!(phrased.contains(&"m-github-prs".to_owned()));
}

#[test]
fn tabs_filter_fixture_messages() {
    let store = fixture_store();
    assert_eq!(list_ids(&store, None, FilterTab::All).len(), 8);

    let unread = list_ids(&store, None, FilterTab::Unread);
    assert_eq!(unread.len(), 4);
    for expected in [
        "m-github-prs",
        "m-fastmail-invoice",
        "m-arch-security",
        "m-zhou-exhibition",
    ] {
        assert!(
            unread.contains(&expected.to_owned()),
            "unread missing {expected}"
        );
    }

    let starred = list_ids(&store, None, FilterTab::Starred);
    assert_eq!(starred.len(), 2);
    assert!(starred.contains(&"m-zhou-exhibition".to_owned()));
    assert!(starred.contains(&"m-rust-wg-notes".to_owned()));

    let attachments = list_ids(&store, None, FilterTab::Attachments);
    assert_eq!(attachments.len(), 2);
    assert!(attachments.contains(&"m-fastmail-invoice".to_owned()));
    assert!(attachments.contains(&"m-rust-wg-notes".to_owned()));

    let signed = list_ids(&store, None, FilterTab::Signed);
    assert_eq!(signed.len(), 4);
    for expected in [
        "m-arch-security",
        "m-rust-wg-agenda",
        "m-rust-wg-notes",
        "m-sent-rust-wg-reply",
    ] {
        assert!(
            signed.contains(&expected.to_owned()),
            "signed missing {expected}"
        );
    }
}

#[test]
fn folders_and_tags_filter_fixture_messages() {
    let store = fixture_store();
    let inbox = FolderId::from("inbox");
    let archive = FolderId::from("archive");
    let sent = FolderId::from("sent");
    let starred = FolderId::from("starred");

    assert_eq!(ids_for(&store, Some(&inbox), FilterTab::All).len(), 5);
    assert_eq!(ids_for(&store, Some(&archive), FilterTab::All).len(), 2);
    assert_eq!(
        ids_for(&store, Some(&sent), FilterTab::All),
        vec!["m-sent-rust-wg-reply".to_owned()]
    );
    let starred_ids = ids_for(&store, Some(&starred), FilterTab::All);
    assert_eq!(starred_ids.len(), 2);
    assert!(starred_ids.contains(&"m-zhou-exhibition".to_owned()));
    assert!(starred_ids.contains(&"m-rust-wg-notes".to_owned()));

    for empty in ["drafts", "trash", "does-not-exist"] {
        let folder = FolderId::from(empty);
        assert!(ids_for(&store, Some(&folder), FilterTab::All).is_empty());
    }

    let tag = |id: &str| -> Vec<String> {
        store
            .list_messages(None, Some(&TagId::from(id)), FilterTab::All, "")
            .expect("tag filter")
            .into_iter()
            .map(|m| m.id.0)
            .collect()
    };
    assert_eq!(tag("tag-oss").len(), 4);
    assert_eq!(tag("tag-work"), vec!["m-rust-wg-notes".to_owned()]);
    assert_eq!(tag("tag-important"), vec!["m-arch-security".to_owned()]);
    assert_eq!(tag("tag-billing"), vec!["m-fastmail-invoice".to_owned()]);
    assert_eq!(tag("tag-reply"), vec!["m-zhou-exhibition".to_owned()]);
    assert!(tag("missing-tag").is_empty());
}

#[test]
fn combined_folder_tab_tag_and_query_filters() {
    let store = fixture_store();
    let inbox = FolderId::from("inbox");

    let inbox_unread = store
        .list_messages(Some(&inbox), None, FilterTab::Unread, "")
        .expect("inbox unread");
    assert_eq!(inbox_unread.len(), 4);

    let inbox_signed = store
        .list_messages(Some(&inbox), None, FilterTab::Signed, "")
        .expect("inbox signed");
    let signed_ids: Vec<String> = inbox_signed.into_iter().map(|m| m.id.0).collect();
    assert_eq!(signed_ids.len(), 2);
    assert!(signed_ids.contains(&"m-arch-security".to_owned()));
    assert!(signed_ids.contains(&"m-rust-wg-notes".to_owned()));

    let inbox_rust = store
        .list_messages(Some(&inbox), None, FilterTab::All, "Rust")
        .expect("inbox rust search");
    assert!(inbox_rust.iter().all(|m| m.folder_id == inbox));
    assert!(inbox_rust
        .iter()
        .any(|m| m.id == MessageId::from("m-rust-wg-notes")));

    let starred_oss = store
        .list_messages(
            None,
            Some(&TagId::from("tag-oss")),
            FilterTab::Starred,
            "IMAP",
        )
        .expect("combined");
    assert_eq!(
        starred_oss
            .iter()
            .map(|m| m.id.0.clone())
            .collect::<Vec<_>>(),
        vec!["m-rust-wg-notes".to_owned()]
    );
}

#[test]
fn delete_and_upsert_keep_fts_index_in_sync() {
    let store = fixture_store();
    let arch = MessageId::from("m-arch-security");
    store.delete_message(&arch).expect("delete");
    assert!(search_ids(&store, "openssl").is_empty());
    assert!(search_ids(&store, "CVE-2026-42117").is_empty());

    let github_id = MessageId::from("m-github-prs");
    let mut github = store
        .get_message(&github_id)
        .expect("get")
        .expect("github present");
    github.summary.subject = "Release train for hato".to_owned();
    github.summary.snippet = "Fresh summary text".to_owned();
    github.body_text = "UniqueQuasarToken appears only here.".to_owned();
    store.upsert_message(&github).expect("upsert");

    let fresh = search_ids(&store, "UniqueQuasarToken");
    assert!(fresh.contains(&"m-github-prs".to_owned()));
    let stale = search_ids(&store, "pull requests");
    assert!(!stale.contains(&"m-github-prs".to_owned()));
    assert!(search_ids(&store, "openssl").is_empty());
}
