use crate::state::Store;

#[tokio::test]
async fn set_tool_auto_keeps_the_tool_once_and_false_forgets_it() {
    let store = Store::in_memory().unwrap();
    store.set_tool_auto("web.fetch", true).await.unwrap();
    store.set_tool_auto("web.fetch", true).await.unwrap();
    store.set_tool_auto("time.now", true).await.unwrap();
    let auto = store.auto_tools().await.unwrap();
    assert_eq!(auto, ["time.now".to_owned(), "web.fetch".to_owned()].into());
    store.set_tool_auto("web.fetch", false).await.unwrap();
    store.set_tool_auto("files.read", false).await.unwrap();
    assert_eq!(store.auto_tools().await.unwrap(), ["time.now".to_owned()].into());
}

/// Auto is kept apart from the grade, so taking a tool off Auto leaves the grade a person set.
#[tokio::test]
async fn set_tool_auto_leaves_the_tools_grade_as_it_was() {
    let store = Store::in_memory().unwrap();
    let grade = synevyr_protocol::methods::Grade::G3;
    store.set_tool_grade("web.fetch", Some(grade)).await.unwrap();
    store.set_tool_auto("web.fetch", true).await.unwrap();
    store.set_tool_auto("web.fetch", false).await.unwrap();
    assert_eq!(store.tool_grades().await.unwrap().get("web.fetch"), Some(&grade));
}
