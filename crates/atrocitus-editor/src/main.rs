use atrocitus::game::enemy::EnemyKind;
use atrocitus::game::inventory::{GroundItemConfig, ItemRarity};
use atrocitus::game::world::{BonfireConfig, EnemySpawnConfig, PropConfig, PropType};
use atrocitus_editor::{format_summary, parse_part_id, EditorSession};
use std::io::{self, BufRead, Write};
use std::path::Path;

const USAGE: &str = "\
Atrocitus Level Editor (standalone RON validator & editor)

USAGE:
    atrocitus-editor validate <area.ron>
    atrocitus-editor inspect <area.ron>
    atrocitus-editor export <input.ron> <output.ron> [--allow-overwrite-template]
    atrocitus-editor interactive <area.ron>";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help") {
        println!("{USAGE}");
        return;
    }

    let result = match args[0].as_str() {
        "validate" if args.len() == 2 => {
            EditorSession::open(Path::new(&args[1])).and_then(|session| {
                session
                    .validate()
                    .map_err(|errs| format!("Validation failed:\n- {}", errs.join("\n- ")))
                    .map(|()| println!("OK: '{}' is valid.", args[1]))
            })
        }
        "inspect" if args.len() == 2 => EditorSession::open(Path::new(&args[1])).map(|session| {
            print!("{}", format_summary(&session.area));
        }),
        "export" if args.len() == 3 || (args.len() == 4 && args[3] == "--allow-overwrite-template") => {
            let allow = args.len() == 4;
            EditorSession::open(Path::new(&args[1])).and_then(|session| {
                session
                    .export_to(Path::new(&args[2]), allow)
                    .map(|()| println!("Exported validated RON to '{}'.", args[2]))
            })
        }
        "interactive" if args.len() == 2 => run_interactive(Path::new(&args[1])),
        _ => Err(format!("invalid arguments\n\n{USAGE}")),
    };

    if let Err(err) = result {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run_interactive(path: &Path) -> Result<(), String> {
    let mut session = EditorSession::open(path)?;
    println!("Loaded '{}'. Type 'help' for commands.", path.display());
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    loop {
        print!("editor> ");
        let _ = stdout.flush();
        let mut line = String::new();
        if stdin
            .lock()
            .read_line(&mut line)
            .map_err(|e| format!("stdin error: {e}"))?
            == 0
        {
            break;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }

        let res: Result<bool, String> = match parts[0] {
            "help" => {
                println!(
                    "Commands: parts | add-prop <part> <PropType> <x> <y> | move-prop <part> <idx> <x> <y> | rm-prop <part> <idx> | add-spawn <part> <EnemyKind> <x> <y> | rm-spawn <part> <idx> | add-loot <part> <x> <y> <count> <name> | bonfire <part> <x> <y> <name> | undo | redo | validate | export <dest> [--allow-overwrite-template] | quit"
                );
                Ok(false)
            }
            "parts" => {
                print!("{}", format_summary(&session.area));
                Ok(false)
            }
            "add-prop" if parts.len() == 5 => {
                let id = parse_part_id(parts[1])?;
                let prop_type: PropType =
                    ron::from_str(parts[2]).map_err(|e| format!("bad PropType: {e}"))?;
                let x = parts[3].parse::<i32>().map_err(|e| e.to_string())?;
                let y = parts[4].parse::<i32>().map_err(|e| e.to_string())?;
                session.add_prop(id, PropConfig { x, y, prop_type })?;
                println!("Added prop (undo={}).", session.undo_len());
                Ok(false)
            }
            "move-prop" if parts.len() == 5 => {
                let id = parse_part_id(parts[1])?;
                let idx = parts[2].parse::<usize>().map_err(|e| e.to_string())?;
                let x = parts[3].parse::<i32>().map_err(|e| e.to_string())?;
                let y = parts[4].parse::<i32>().map_err(|e| e.to_string())?;
                session.move_prop(id, idx, x, y)?;
                println!("Moved prop {idx}.");
                Ok(false)
            }
            "rm-prop" if parts.len() == 3 => {
                let id = parse_part_id(parts[1])?;
                let idx = parts[2].parse::<usize>().map_err(|e| e.to_string())?;
                let removed = session.remove_prop(id, idx)?;
                println!("Removed {:?}.", removed.prop_type);
                Ok(false)
            }
            "add-spawn" if parts.len() == 5 => {
                let id = parse_part_id(parts[1])?;
                let kind: EnemyKind =
                    ron::from_str(parts[2]).map_err(|e| format!("bad EnemyKind: {e}"))?;
                let x = parts[3].parse::<f32>().map_err(|e| e.to_string())?;
                let y = parts[4].parse::<f32>().map_err(|e| e.to_string())?;
                session.add_enemy_spawn(id, EnemySpawnConfig { kind, x, y })?;
                println!("Added enemy spawn.");
                Ok(false)
            }
            "rm-spawn" if parts.len() == 3 => {
                let id = parse_part_id(parts[1])?;
                let idx = parts[2].parse::<usize>().map_err(|e| e.to_string())?;
                let removed = session.remove_enemy_spawn(id, idx)?;
                println!("Removed {:?} spawn.", removed.kind);
                Ok(false)
            }
            "add-loot" if parts.len() >= 6 => {
                let id = parse_part_id(parts[1])?;
                let x = parts[2].parse::<f32>().map_err(|e| e.to_string())?;
                let y = parts[3].parse::<f32>().map_err(|e| e.to_string())?;
                let count = parts[4].parse::<u32>().map_err(|e| e.to_string())?;
                let name = parts[5..].join(" ");
                session.add_ground_item(
                    id,
                    GroundItemConfig {
                        x,
                        y,
                        name,
                        count,
                        rarity: ItemRarity::Common,
                        description: "Placed via atrocitus-editor.".into(),
                        category: "Material".into(),
                    },
                )?;
                println!("Added loot item.");
                Ok(false)
            }
            "bonfire" if parts.len() >= 5 => {
                let id = parse_part_id(parts[1])?;
                let x = parts[2].parse::<f32>().map_err(|e| e.to_string())?;
                let y = parts[3].parse::<f32>().map_err(|e| e.to_string())?;
                let name = parts[4..].join(" ");
                session.set_bonfire(id, Some(BonfireConfig { x, y, name }))?;
                println!("Updated bonfire.");
                Ok(false)
            }
            "undo" => {
                println!("{}", if session.undo() { "Undid last edit." } else { "Nothing to undo." });
                Ok(false)
            }
            "redo" => {
                println!("{}", if session.redo() { "Redid edit." } else { "Nothing to redo." });
                Ok(false)
            }
            "validate" => {
                session
                    .validate()
                    .map_err(|errs| format!("Validation failed:\n- {}", errs.join("\n- ")))?;
                println!("OK: area is valid.");
                Ok(false)
            }
            "export" if parts.len() == 2 || (parts.len() == 3 && parts[2] == "--allow-overwrite-template") => {
                let allow = parts.len() == 3;
                session.export_to(Path::new(parts[1]), allow)?;
                println!("Exported to '{}'.", parts[1]);
                Ok(false)
            }
            "quit" | "exit" => Ok(true),
            other => Err(format!("unknown or malformed command '{other}' (type 'help')")),
        };

        match res {
            Ok(true) => break,
            Ok(false) => {}
            Err(e) => eprintln!("Error: {e}"),
        }
    }
    Ok(())
}
