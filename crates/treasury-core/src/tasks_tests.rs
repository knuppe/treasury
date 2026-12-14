use super::*;

fn find(id: &str) -> TaskInfo {
    list()
        .into_iter()
        .find(|t| t.id == id)
        .expect("task in the list")
}

#[test]
fn progress_is_listed_and_the_end_is_recorded() {
    let mut id = String::new();
    let out = run(TaskKind::IndicesSync, TaskOrigin::User, true, || {
        CURRENT.with(|c| id = lock(c.borrow().as_ref().unwrap()).id.clone());
        stage(TaskStage::Indices);
        set_total(Some(3));
        detail("IPCA");
        advance();
        let t = find(&id);
        assert_eq!(t.status, TaskStatus::Running);
        assert_eq!((t.done, t.total), (1, Some(3)));
        assert_eq!(t.detail.as_deref(), Some("IPCA"));
        assert_eq!(t.stage, Some(TaskStage::Indices));
        // Task inside a task becomes a step of the same one.
        run(TaskKind::MarketSync, TaskOrigin::User, true, || Ok(()))?;
        Ok(7)
    })
    .unwrap();
    assert_eq!(out, 7);
    let t = find(&id);
    assert_eq!(t.status, TaskStatus::Done);
    assert!(t.finished_at.is_some());
    // Outside a task, the markers do nothing.
    advance();
    assert!(!cancelled());
}

#[test]
fn cancel_is_cooperative_and_snoozes_the_routine() {
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let worker = std::thread::spawn(move || {
        run(TaskKind::ResearchSync, TaskOrigin::Auto, true, || {
            CURRENT.with(|c| {
                tx.send(lock(c.borrow().as_ref().unwrap()).id.clone())
                    .unwrap()
            });
            wait.recv().unwrap();
            check()?;
            Ok(())
        })
    });
    let id = rx.recv().unwrap();
    let info = cancel(&id).unwrap();
    assert!(info.cancelling);
    go.send(()).unwrap();
    let res = worker.join().unwrap();
    assert!(matches!(res, Err(Error::Cancelled)));
    assert_eq!(find(&id).status, TaskStatus::Cancelled);
    assert!(snoozed(TaskKind::ResearchSync));
    assert!(cancel("nao-existe").is_err());
}

#[test]
fn a_vault_lock_interrupts_without_failing_or_snoozing() {
    let mut id = String::new();
    let res: Result<()> = run(TaskKind::MailSync, TaskOrigin::Auto, true, || {
        CURRENT.with(|c| id = lock(c.borrow().as_ref().unwrap()).id.clone());
        Err(Error::Locked)
    });
    assert!(matches!(res, Err(Error::Locked)));
    let t = find(&id);
    assert_eq!(t.status, TaskStatus::Cancelled);
    assert!(t.error.is_some());
    // The routine resumes after the next unlock instead of waiting an hour.
    assert!(!snoozed(TaskKind::MailSync));
}

#[test]
fn failures_keep_the_message_and_uncancellable_refuses() {
    let t = Task::start(TaskKind::UpdateDownload, TaskOrigin::Auto, false);
    let id = t.id();
    assert!(cancel(&id).is_err());
    t.bytes(512, Some(1024));
    assert!(find(&id).bytes);
    t.finish::<()>(&Err(Error::invalid("assinatura inválida")));
    let info = find(&id);
    assert_eq!(info.status, TaskStatus::Failed);
    assert_eq!(info.error.as_deref(), Some("assinatura inválida"));
}
