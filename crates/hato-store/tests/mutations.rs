#![forbid(unsafe_code)]
mod common;

use common::{folder_unread, list_ids, fixture_store};
use hato_domain::{FilterTab, FolderId, MessageId, TagId};
use hato_store::StoreError;

#[test]
fn set_read_updates_tabs_and_folder_counts() {
    let store = fixture_store();
    let zhou = MessageId::from("m-zhou-exhibition");
    assert_eq!(folder_unread(&store, "inbox"), 4);
    assert_eq!(folder_unread(&store, "starred"), 1);

    store.set_read(&zhou, true).expect("mark read");
    assert_eq!(folder_unread(&store, "inbox"), 3);
    assert_eq!(folder_unread(&store, "starred"), 0);
    let unread = list_ids(&store, None, FilterTab::Unread);
    assert!(!unread.contains(&"m-zhou-exhibition".to_owned()));
    assert_eq!(unread.len(), 3);
    let message = store.get_message(&zhou).unwrap().unwrap();
    assert!(message.summary.is_read);

    store.set_read(&zhou, false).expect("mark unread");
    assert_eq!(folder_unread(&store, "inbox"), 4);
    assert_eq!(folder_unread(&store, "starred"), 1);
}

#[test]
fn set_starred_updates_virtual_starred_folder_and_tab() {
    let store = fixture_store();
    let github = MessageId::from("m-github-prs");
    store.set_starred(&github, true).expect("star");
    let starred_folder = FolderId::from("starred");
    let starred = list_ids(&store, Some(&starred_folder), FilterTab::All);
    assert_eq!(starred.len(), 3);
    assert!(starred.contains(&"m-github-prs".to_owned()));
    assert_eq!(list_ids(&store, None, FilterTab::Starred).len(), 3);
    assert_eq!(folder_unread(&store, "starred"), 2);

    store.set_starred(&github, false).expect("unstar");
    let starred = list_ids(&store, Some(&starred_folder), FilterTab::All);
    assert_eq!(starred.len(), 2);
    assert!(!starred.contains(&"m-github-prs".to_owned()));
    assert!(
        !store
            .get_message(&github)
            .unwrap()
            .unwrap()
            .summary
            .is_starred
    );
}

#[test]
fn move_to_folder_updates_views_and_unread_counts() {
    let store = fixture_store();
    let github = MessageId::from("m-github-prs");
    let inbox = FolderId::from("inbox");
    let archive = FolderId::from("archive");

    store.move_to_folder(&github, &archive).expect("move");
    let inbox_ids = list_ids(&store, Some(&inbox), FilterTab::All);
    assert_eq!(inbox_ids.len(), 4);
    assert!(!inbox_ids.contains(&"m-github-prs".to_owned()));
    let archive_ids = list_ids(&store, Some(&archive), FilterTab::All);
    assert_eq!(archive_ids.len(), 3);
    assert!(archive_ids.contains(&"m-github-prs".to_owned()));
    assert_eq!(folder_unread(&store, "inbox"), 3);
    assert_eq!(folder_unread(&store, "archive"), 1);

    let moved = store.get_message(&github).unwrap().unwrap();
    assert_eq!(moved.summary.folder_id, archive);

    store.move_to_folder(&github, &inbox).expect("move back");
    assert_eq!(folder_unread(&store, "inbox"), 4);
}

#[test]
fn add_tag_is_idempotent_and_filters_by_tag() {
    let store = fixture_store();
    let invoice = MessageId::from("m-fastmail-invoice");
    let oss = TagId::from("tag-oss");

    store.add_tag(&invoice, &oss).expect("add tag");
    store.add_tag(&invoice, &oss).expect("add tag again");
    let message = store.get_message(&invoice).unwrap().unwrap();
    let oss_count = message
        .summary
        .tags
        .iter()
        .filter(|tag| **tag == oss)
        .count();
    assert_eq!(oss_count, 1);
    assert!(
        message
            .summary
            .tags
            .contains(&TagId::from("tag-billing"))
    );

    let tagged: Vec<String> = store
        .list_messages(None, Some(&oss), FilterTab::All, "")
        .expect("filter by tag")
        .into_iter()
        .map(|m| m.id.0)
        .collect();
    assert_eq!(tagged.len(), 5);
    assert!(tagged.contains(&"m-fastmail-invoice".to_owned()));
}

#[test]
fn delete_message_removes_tags_and_fts_entry() {
    let store = fixture_store();
    let invoice = MessageId::from("m-fastmail-invoice");
    assert!(store.get_message(&invoice).unwrap().is_some());

    store.delete_message(&invoice).expect("delete");
    assert!(store.get_message(&invoice).unwrap().is_none());
    let tag_filtered = store
        .list_messages(
            None,
            Some(&TagId::from("tag-billing")),
            FilterTab::All,
            "",
        )
        .expect("tag lookup");
    assert!(tag_filtered.is_empty());
    let search = store
        .list_messages(None, None, FilterTab::All, "invoice")
        .expect("search");
    assert!(search.is_empty());

    let all = list_ids(&store, None, FilterTab::All);
    assert_eq!(all.len(), 7);
    assert!(!all.contains(&"m-fastmail-invoice".to_owned()));
    store.delete_message(&invoice).expect("delete again");
}

#[test]
fn mutations_on_unknown_records_return_not_found() {
    let store = fixture_store();
    let missing_msg = MessageId::from("m-missing");
    let known_folder = FolderId::from("archive");
    let missing_folder = FolderId::from("no-such-folder");
    let known_tag = TagId::from("tag-oss");
    let missing_tag = TagId::from("tag-missing");

    assert!(matches!(
        store.set_read(&missing_msg, true),
        Err(StoreError::NotFound(_))
    ));
    assert!(matches!(
        store.set_starred(&missing_msg, true),
        Err(StoreError::NotFound(_))
    ));
    assert!(matches!(
        store.move_to_folder(&missing_msg, &known_folder),
        Err(StoreError::NotFound(_))
    ));
    let github = MessageId::from("m-github-prs");
    assert!(matches!(
        store.move_to_folder(&github, &missing_folder),
        Err(StoreError::NotFound(_))
    ));
    assert!(matches!(
        store.add_tag(&missing_msg, &known_tag),
        Err(StoreError::NotFound(_))
    ));
    assert!(matches!(
        store.add_tag(&github, &missing_tag),
        Err(StoreError::NotFound(_))
    ));
    assert!(store.delete_message(&missing_msg).is_ok());
}
