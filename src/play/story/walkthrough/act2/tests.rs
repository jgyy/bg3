//! Tests of the second act's answers.

use super::*;

#[test]
fn the_drider_is_talked_out_of_his_lantern() {
    use crate::play::dialog::{choose, Answer};
    let pick = |texts: &[&'static str]| {
        let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect();
        choose(&offered, DRIDER_ANSWERS, DRIDER_AVOID).map(|i| texts[i])
    };
    // (The lines of SCL_Drider_PlayersAmbush, as a barbarian is offered them.)
    assert_eq!(pick(&["1. The Absolute protected me.", "2. Never mind me, how have you survived the curse?", "3. [BARBARIAN] ROAR.", "4. Attack the drider."]), Some("1. The Absolute protected me."));
    assert_eq!(
        pick(&["1. [DECEPTION] The Absolute guided me to you. She said I was to take yours.", "2. Lantern? Is that what protects you out here?", "3. Attack the drider."]),
        Some("2. Lantern? Is that what protects you out here?")
    );
    assert_eq!(
        pick(&[
            "1. [INTIMIDATION] That lantern is mine - by order of the Absolute. Drop it, or I'll boil your brain inside your skull.",
            "2. [BARBARIAN] [INTIMIDATION] No - that lantern is mine, by order of the Absolute. Give it - now.",
            "3. Thank you - let's go.",
            "4. Or I could kill you and take that light.",
        ]),
        Some("2. [BARBARIAN] [INTIMIDATION] No - that lantern is mine, by order of the Absolute. Give it - now.")
    );
    assert_eq!(pick(&["1. Good. You may go now.", "2. So how does this work, exactly?", "3. Attack the drider."]), Some("1. Good. You may go now."));
    assert_eq!(
        pick(&["1. [DECEPTION] The Absolute has blessed you. You will be safe.", "2. [BARBARIAN] [INTIMIDATION] GO. NOW.", "3. Attack the drider."]),
        Some("2. [BARBARIAN] [INTIMIDATION] GO. NOW.")
    );
    // (Anybody else's: the lines without a class.)
    assert_eq!(
        pick(&["1. [DECEPTION] The Absolute has blessed you. You will be safe.", "2. [INTIMIDATION] The Absolute wants you to go. Now!", "3. Attack the drider."]),
        Some("2. [INTIMIDATION] The Absolute wants you to go. Now!")
    );
}
