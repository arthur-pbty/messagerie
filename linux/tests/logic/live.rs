use std::{cell::RefCell, rc::Rc};

use messagerie_linux::live::Live;

/// Un écran : ce qu'il a montré.
type Seen = Rc<RefCell<Vec<i32>>>;

#[test]
fn a_change_is_seen_once() {
    let (live, seen) = (Live::new(1), Seen::default());
    live.show(&seen, |seen, value| seen.borrow_mut().push(value));
    live.set(2);
    live.set(2);
    assert_eq!(*seen.borrow(), [1, 2]);
}

#[test]
fn a_closed_screen_is_forgotten() {
    let (live, seen, count) = (Live::new(1), Seen::default(), Rc::new(()));
    let kept = count.clone();
    live.watch(&seen, move |seen, value| {
        let _ = &kept;
        seen.borrow_mut().push(value);
    });
    assert_eq!(Rc::strong_count(&count), 2);
    drop(seen);
    live.set(2);
    assert_eq!(Rc::strong_count(&count), 1);
}

#[test]
fn an_answer_can_change_it_again() {
    let (live, seen) = (Rc::new(Live::new(0)), Seen::default());
    let again = live.clone();
    live.watch(&seen, move |_, value| again.set(value.min(1)));
    live.watch(&seen, |seen, value| seen.borrow_mut().push(value));
    live.set(5);
    assert_eq!(live.get(), 1);
    assert_eq!(seen.borrow().last(), Some(&1));
}
