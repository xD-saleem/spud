use super::*;

#[test]
fn window_addressing() {
    let data = b"0123456789";
    let w = Bytes::window(&data[3..7], 3, 10);
    assert_eq!(w.get(3), Some(&b'3'));
    assert_eq!(w.get(2), None);
    assert_eq!(w.get(7), None);
    assert_eq!(w.range(4..20), Some(&b"456"[..]));
    assert_eq!(w.range(1..5), None);
    assert_eq!(w.end(), 7);
    assert!(!w.reaches_eof());
    assert!(Bytes::whole(data).reaches_eof());
}
