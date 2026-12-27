//! What the graphics card draws must look like what the processor draws: the scenes of card.coli
//! with COLIBRI_CARD=0, then 1, then with a card that goes away in the middle. Where there is no
//! card, both are the processor. (On Windows it may be the card that is only a program, "WARP".)

use std::path::Path;
use std::process::Command;

/// Did the card draw, and the color of each point.
fn run(scene: usize, card: usize, keys: &Path) -> (bool, Vec<[i32; 3]>) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
    c.args(["run", "tests/card.coli", &scene.to_string(), "tests/ok/parts"]).current_dir(env!("CARGO_MANIFEST_DIR"));
    let o = c.env("COLIBRI_CARD", card.to_string()).env("COLIBRI_NO_WINDOW", keys).output().unwrap();
    assert!(o.status.success(), "scene {scene}, card {card}: {}", String::from_utf8_lossy(&o.stderr));
    let text = String::from_utf8(o.stdout).unwrap();
    let (first, points) = text.split_once('\n').unwrap();
    let part = |c: &str, k: usize| i32::from_str_radix(&c[k..k + 2], 16).unwrap();
    (first.trim() == "true", points.split_whitespace().map(|c| [part(c, 1), part(c, 3), part(c, 5)]).collect())
}

#[test]
fn the_card_draws_the_same() {
    let dir = std::env::temp_dir().join(format!("colibri-card-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, size) in [("plain", "240 200"), ("double", "480 400")] {
        let keys = dir.join(name);
        std::fs::write(&keys, format!("100\n1 size {size}\n")).unwrap();
        for scene in 0..6 {
            let here = run(scene, 0, &keys).1;
            assert_eq!(here.len(), 240 * 200);
            for card in [1, 2, 3] {
                let (drew, there) = run(scene, card, &keys);
                eprintln!("scene {scene}, {name}, card {card}: {}", if drew { "drawn by the card" } else { "no card" });
                assert!(drew || card > 1 || !cfg!(windows) || std::env::var_os("GITHUB_ACTIONS").is_none(), "every Windows has WARP");
                let away: Vec<i32> = here.iter().zip(&there).map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs()).max().unwrap()).collect();
                let (most, average) = (away.iter().max().unwrap(), away.iter().sum::<i32>() / away.len() as i32);
                let edges = away.iter().filter(|a| **a > 40).count();
                // the edges of triangles, and pictures seen from far away, can be a little different
                let fine = if scene == 3 { average < 7 && edges < 1500 } else { *most <= 10 };
                assert!(fine && here.len() == there.len(), "scene {scene}, {name}, card {card}: {most} at most, {average} on average, {edges} points are another color");
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}
