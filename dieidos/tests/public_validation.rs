//! A person's validation in the public register (4.1.c, [Proposed]).

#[test]
fn a_validation_is_named_on_the_line_it_measures() {
    let v: serde_json::Value = serde_json::from_str(include_str!("../vectors/dieidos-v3.json")).unwrap();
    let b = dieidos::parse(v["pangram"]["glyph"].as_str().unwrap()).unwrap();
    let public = dieidos::write(&dieidos::rules::to_public(&b), dieidos::Form::Glyph);
    // the bare ✓ is gone; the measured line comes back, its validator named
    assert!(!public.lines().any(|l| l.trim_end().ends_with("   ✓")), "{public}");
    assert!(public.contains("[vous → service]   Ⓨa ⇆:3 Ⓣi ✓h"), "{public}");
    // and the one reader accepts the public text
    dieidos::parse(&public).unwrap_or_else(|e| panic!("{e}\n{public}"));
}
