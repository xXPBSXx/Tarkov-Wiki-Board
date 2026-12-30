use twb::model::*;
use twb::wiki;

fn page(n: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/pages/{n}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn show(n: &str) -> String {
    let p = wiki::parse_page(&page(n)).unwrap();
    let mut s = format!("=== {} ({} elements)\n", p.title, p.elems.len());
    for e in &p.elems {
        s += &match &e.kind {
            Kind::Doc(d) => {
                let tables = d.blocks.iter().filter(|b| matches!(b, Block::Table { .. })).count();
                format!("  [{}] doc '{}' blocks={} tables={tables}\n", e.key, d.title, d.blocks.len())
            }
            Kind::Image { img, title, caption } => format!("  [{}] image '{title}' '{caption}' {}x{}\n", e.key, img.w, img.h),
            _ => String::new(),
        };
    }
    s
}

#[test]
fn dump() {
    for n in ["Passion_for_Ergonomics", "Gunsmith_-_M4A1", "Mechanic", "Customs", "Terminal", "Colt_M4A1_5.56x45_assault_rifle", "Ballistics", "Quests"] {
        println!("{}", show(n).lines().take(40).collect::<Vec<_>>().join("\n"));
    }
}

#[test]
fn quest_elements() {
    let p = wiki::parse_page(&page("Passion_for_Ergonomics")).unwrap();
    let keys: Vec<&str> = p.elems.iter().map(|e| e.key.as_str()).collect();
    for k in ["text:Objectives", "text:Rewards", "text:Dialogue", "text:Guide", "table:Guide", "img:Passion_for_Ergonomics_Map.png", "img:Passion_for_Ergonomics_Spawn_4.png"] {
        assert!(keys.contains(&k), "{k} missing in {keys:?}");
    }
    assert!(keys.iter().all(|k| !k.contains("navbox")));
    let unique: std::collections::HashSet<_> = keys.iter().collect();
    assert_eq!(unique.len(), keys.len());
}

#[test]
fn map_versions() {
    for n in ["Customs", "Streets_of_Tarkov", "Terminal"] {
        let v = wiki::parse_map_versions(&page(n)).unwrap();
        println!("{n}: {:?}", v.iter().map(|m| (&m.label, m.img.w, m.img.h)).collect::<Vec<_>>());
        assert!(v.len() >= 2, "{n}");
    }
    let l = wiki::parse_locations(&page("Map_of_Tarkov"));
    println!("{l:?}");
    assert_eq!(l.len(), 13);
}

#[test]
fn addresses() {
    assert_eq!(wiki::title_from_link("https://escapefromtarkov.fandom.com/wiki/Passion_for_Ergonomics").as_deref(), Some("Passion for Ergonomics"));
    assert_eq!(wiki::title_from_link("/wiki/Gunsmith_-_M4A1#Guide").as_deref(), Some("Gunsmith - M4A1"));
    assert_eq!(wiki::title_from_link("/wiki/File:Abc.png"), None);
    assert_eq!(wiki::title_from_link("https://example.com/wiki/Abc"), None);
    let u = "https://static.wikia.nocookie.net/x/images/a/a3/M.jpg/revision/latest/scale-to-width-down/800?cb=2026";
    let o = wiki::original(u);
    assert_eq!(o, "https://static.wikia.nocookie.net/x/images/a/a3/M.jpg/revision/latest?cb=2026");
    assert_eq!(wiki::scaled(&o, 360), "https://static.wikia.nocookie.net/x/images/a/a3/M.jpg/revision/latest/scale-to-width-down/360?cb=2026");
    assert_eq!(wiki::dec("5.56x45_%C3%A4"), "5.56x45_ä");
}
