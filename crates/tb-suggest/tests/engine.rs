mod common;

use std::sync::mpsc;
use std::time::Duration;

use tb_suggest::{Engine, Question, Sources};

#[test]
fn a_question_is_answered_with_its_id() {
    let session = common::Session::new(Sources::default());
    assert_eq!(session.ask("ls", None).id, 1);
}

#[test]
fn dropping_the_engine_ends_its_thread() {
    let (held, ended) = mpsc::channel::<()>();
    let engine = Engine::new(
        Sources::default(),
        Box::new(move || {
            let _ = held.send(());
        }),
    );
    engine.ask(Question::default());
    ended.recv_timeout(Duration::from_secs(5)).unwrap();
    drop(engine);
    assert_eq!(
        ended.recv_timeout(Duration::from_secs(5)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
}
