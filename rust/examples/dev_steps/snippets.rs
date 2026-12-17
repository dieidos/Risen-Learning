//! What you write for each step of the developer Hello Worlds, printed before what it gives (keyed by the step's title).

pub const WORLD: &[(&str, &str)] = &[
    ("use_idea: a wrapped function", "let price = use_idea(price);\nprice.impact((2, 3));                // 6, as before"),
    ("send = use_choice(send): closed", "let send = use_choice(use_idea(send));\nsend.impact(6);                      // panics held: nobody approved a caller yet"),
    ("use_map(): the call graph", "let map = use_map();                 // kept in .risen-learning/, at the git root"),
    ("map.simulate(): the three rules", "println!(\"{}\", map.simulate());"),
    ("map.anticipate(without=…)", "println!(\"{}\", map.anticipate(&[], &[\"price\"]));"),
    ("Duplicates are caught.", "let times = use_idea(times);         // an agent's copy of price()\nmap.simulate().code();               // 1; once the agent keeps price() alone, 0"),
    ("Contradictions are flagged.", "let mine = use_idea(mine);           // the access check\n// the agent's change: read() goes to store() itself, not mine(user)\nmap.simulate().contradiction;        // bypassed check, code 1"),
    ("Silos are flagged.", "let mut replayed = map.simulate();   // silo: to look at, code 0\nreplayed.prove(&client)?;            // proven by the engine: code 1"),
    ("A sensitive function stays closed", "let board = Board::open(\"send-team\", \".\", Some(\"agent-a\"), None, None)?;\nsend.impact(6);                      // Held: a decision waits"),
    ("the committed graph: once saved", "$ risen-learning map --save          # then commit .risen-learning/\nuse_choice(());                      // from now on, only what is new"),
];

pub const SHOP: &[(&str, &str)] = &[
    ("use_idea: a wrapped function", "let total = use_idea(total);\ntotal.impact(vec![(3, 1.5)]);        // 4.5, as before"),
    ("pay = use_choice(pay): closed", "let pay = use_choice(use_idea(pay));\npay.impact((\"ada\".into(), 10));      // panics held: nobody approved a caller yet"),
    ("use_map(): the call graph", "let map = use_map();                 // kept in .risen-learning/, at the git root"),
    ("map.simulate(): the three rules", "println!(\"{}\", map.simulate());"),
    ("map.anticipate(without=…)", "println!(\"{}\", map.anticipate(&[], &[\"total\"]));"),
    ("Duplicates are caught.", "let line_sum = use_idea(line_sum);   // an agent's copy of total()\nmap.simulate().code();               // 1; once the agent keeps total() alone, 0"),
    ("Contradictions are flagged.", "let orders = use_idea(orders);       // the access check\n// the agent's change: export() reads rows() itself, not orders(user)\nmap.simulate().contradiction;        // bypassed check, code 1"),
    ("Silos are flagged.", "let mut replayed = map.simulate();   // silo: to look at, code 0\nreplayed.prove(&client)?;            // proven by the engine: code 1"),
    ("A sensitive function stays closed", "let board = Board::open(\"pay-team\", \".\", Some(\"agent-a\"), None, None)?;\npay.impact((\"ada\".into(), 10));      // Held: a decision waits"),
    ("Only the entry call is gated", "fn refund((user, amount): (String, i64)) -> String { pay.impact((user, -amount)) }\nmap.simulate().code();               // 2, until a person runs `risen-learning map --save`"),
    ("the committed graph: once saved", "$ risen-learning map --save          # then commit .risen-learning/\nuse_choice(());                      // from now on, only what is new"),
];

pub const ACCOUNTS: &[(&str, &str)] = &[
    ("use_idea: a wrapped function", "let valid_email = use_idea(valid_email);\nvalid_email.impact(\"ada@x.io\".into()); // true, as before"),
    ("Not sure? It asks, you decide.", "let Some(days) = inactive_days else {\n    use_choice(\"no activity date: close the account or keep it?\")?;\n    return Ok(false);\n};"),
    ("use_map(): the call graph", "let map = use_map();                 // kept in .risen-learning/, at the git root"),
    ("map.simulate(): the three rules", "println!(\"{}\", map.simulate());"),
    ("map.anticipate(without=…)", "println!(\"{}\", map.anticipate(&[], &[\"to_close\"]));"),
    ("Duplicates are caught.", "let email_ok = use_idea(email_ok);   // an agent's copy of valid_email()\nmap.simulate().code();               // 1; once the agent keeps one, 0"),
    ("Contradictions are flagged.", "let find = use_idea(find);           // the access check\n// the agent's change: contact() reads users() itself, not find(who, name)\nmap.simulate().contradiction;        // bypassed check, code 1"),
    ("Silos are flagged.", "// nothing calls migrate_v1() any more (index.scip: who calls whom)\nlet mut replayed = map.simulate();   // silo: to look at, code 0\nreplayed.prove(&client)?;            // proven by the engine: code 1"),
    ("Nothing else to read", "let delete_account = use_choice(use_idea(delete_account));\n$ risen-learning map simulate        # 1: back to the agent; 2: a person reads the new calls\n$ risen-learning map --save          # the person's yes"),
    ("the readings: use_map(focus=…)", "board.map_around(&email_ok);         // the graph around one function"),
];
