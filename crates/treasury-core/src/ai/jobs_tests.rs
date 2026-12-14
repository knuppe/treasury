use super::*;

#[test]
fn external_tool_waits_for_the_user_and_cancel_declines() {
    let rt = std::sync::Arc::new(Runtime::default());
    let job = rt.new_job(JobKind::Chat, AiTask::Chat, None);
    let (rt2, job2) = (rt.clone(), job.clone());
    let t =
        std::thread::spawn(move || rt2.ask_external(&job2, "srv", "Celular", "abrir_app", "{}"));
    // The request shows up in the events; the person allows it.
    let request_id = loop {
        let pending: Vec<Id> = rt.external.lock().unwrap().keys().cloned().collect();
        if let Some(id) = pending.first() {
            break id.clone();
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    rt.decide_external(&request_id, true, false).unwrap();
    assert!(t.join().unwrap());
    assert!(
        rt.decide_external(&request_id, false, false).is_err(),
        "already answered"
    );
    // Cancelling the conversation declines what was waiting.
    let (rt3, job3) = (rt.clone(), job.clone());
    let t = std::thread::spawn(move || rt3.ask_external(&job3, "srv", "Celular", "ligar", "{}"));
    while rt.external.lock().unwrap().is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    rt.cancel(&job.id).unwrap();
    assert!(!t.join().unwrap());
}

#[test]
fn allowing_in_the_conversation_skips_the_next_asks_for_that_server() {
    let rt = std::sync::Arc::new(Runtime::default());
    let job = rt.new_job(JobKind::Chat, AiTask::Chat, Some("conv-1".into()));
    let wait_pending = |rt: &Runtime| loop {
        let id = rt.external.lock().unwrap().keys().next().cloned();
        if let Some(id) = id {
            break id;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    let (rt2, job2) = (rt.clone(), job.clone());
    let t = std::thread::spawn(move || rt2.ask_external(&job2, "srv", "Celular", "tap", "{}"));
    let id = wait_pending(&rt);
    rt.decide_external(&id, true, true).unwrap();
    assert!(t.join().unwrap());
    assert!(job.events_after(0).iter().any(|e| matches!(
        e.event,
        JobEventKind::ExternalDecision {
            remembered: true,
            ..
        }
    )));
    // The next call to the same server in the same conversation goes straight through.
    assert!(rt.ask_external(&job, "srv", "Celular", "swipe", "{}"));
    assert!(rt.external.lock().unwrap().is_empty());
    // Another conversation (or another server) asks again.
    let other = rt.new_job(JobKind::Chat, AiTask::Chat, Some("conv-2".into()));
    let (rt3, other2) = (rt.clone(), other.clone());
    let t = std::thread::spawn(move || rt3.ask_external(&other2, "srv", "Celular", "tap", "{}"));
    let id = wait_pending(&rt);
    rt.decide_external(&id, false, true).unwrap();
    assert!(!t.join().unwrap(), "declining does not grant");
    // Locking the vault forgets the grants.
    rt.forget_external_grants(None);
    let (rt4, job4) = (rt.clone(), job.clone());
    let t = std::thread::spawn(move || rt4.ask_external(&job4, "srv", "Celular", "tap", "{}"));
    let id = wait_pending(&rt);
    rt.decide_external(&id, true, false).unwrap();
    assert!(t.join().unwrap());
}

#[test]
fn job_list_shows_title_activity_and_cancelling() {
    let rt = Runtime::default();
    let job = rt.new_job(JobKind::Chat, AiTask::Chat, None);
    job.set_title("  Categorize   os lançamentos\nde outubro  ");
    job.push(JobEventKind::ToolCall {
        name: "query_transactions".into(),
        summary: "Lendo os lançamentos de outubro".into(),
    });
    let info = rt.list().remove(0);
    assert_eq!(
        info.title.as_deref(),
        Some("Categorize os lançamentos de outubro")
    );
    assert_eq!(
        info.activity.as_deref(),
        Some("Lendo os lançamentos de outubro")
    );
    assert_eq!(info.status, JobStatus::Running);
    assert!(!info.cancelling);

    rt.cancel(&job.id).unwrap();
    assert!(
        rt.list()[0].cancelling,
        "cancellation requested, still running"
    );
    job.finish(JobStatus::Cancelled, None, None);
    let info = rt.list().remove(0);
    assert_eq!(info.status, JobStatus::Cancelled);
    assert!(!info.cancelling && info.finished_at.is_some());

    let long = "x".repeat(300);
    job.set_title(&long);
    assert_eq!(rt.list()[0].title.as_ref().unwrap().chars().count(), 121);
}
