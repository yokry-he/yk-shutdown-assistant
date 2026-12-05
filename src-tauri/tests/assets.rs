use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn png_size(path: &std::path::Path) -> (u32, u32) {
    let bytes = fs::read(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    assert!(bytes.len() > 24, "{}", path.display());
    assert_eq!(
        &bytes[0..8],
        &[137, 80, 78, 71, 13, 10, 26, 10],
        "{}",
        path.display()
    );
    let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    (w, h)
}

#[test]
fn sprite_packs_match_the_design() {
    let states = [
        ("idle", 8, true),
        ("blink", 4, false),
        ("groom", 10, false),
        ("walk", 8, true),
        ("happy", 6, false),
        ("talk", 4, true),
        ("alert", 6, true),
        ("sign", 10, false),
        ("yawn", 10, false),
        ("sleepy", 8, true),
        ("sleeping", 6, true),
        ("wave", 12, false),
        ("relief", 8, false),
        ("drag", 4, true),
        ("drop", 5, false),
        ("peek", 6, false),
    ];
    let mut total = 0;
    for (id, frames, _) in states {
        total += frames;
    }
    assert_eq!(total, 115);

    for skin in ["kitten", "fox", "penguin", "cloud"] {
        let dir = root().join("public/skins").join(skin);
        let pack: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join("pack.json")).unwrap()).unwrap();
        assert_eq!(pack["id"], skin);
        assert_eq!(pack["type"], "sprite");
        assert_eq!(pack["frame"]["w"], 192);
        assert_eq!(pack["frame"]["scale"], 2);
        let map = pack["states"].as_object().unwrap();
        assert_eq!(map.len(), 16);
        for (name, frames, _loop) in states {
            let state = &map[name];
            assert_eq!(state["frames"], frames, "{skin}/{name}");
            assert_eq!(state["file"], format!("{name}.png"));
            let (w, h) = png_size(&dir.join(format!("{name}.png")));
            assert_eq!(h, 384, "{skin}/{name} height");
            assert_eq!(w, 384 * frames as u32, "{skin}/{name} width");
        }
        let (w, h) = png_size(&dir.join("preview.png"));
        assert_eq!((w, h), (192, 192));
        assert!(dir.join("lines.zh-CN.json").is_file());
        assert!(dir.join("lines.en-US.json").is_file());
        assert!(fs::metadata(dir.join("sounds/hello.ogg")).unwrap().len() > 200);
        assert!(fs::metadata(dir.join("sounds/hello.mp3")).unwrap().len() > 200);
    }
}

#[test]
fn bundled_sounds_exist() {
    for name in [
        "chime",
        "warn-1min",
        "tick",
        "goodbye",
        "todo-ding",
        "done",
        "pet-click",
        "pet-hello",
        "pet-yawn",
        "relief",
        "drop",
        "error",
    ] {
        for ext in ["ogg", "mp3"] {
            let path = root().join("public/sounds").join(format!("{name}.{ext}"));
            let len = fs::metadata(&path)
                .unwrap_or_else(|err| panic!("{}: {err}", path.display()))
                .len();
            assert!(len > 150, "{} is {len} bytes", path.display());
        }
    }
    assert!(root().join("public/sounds/LICENSE.md").is_file());
}
