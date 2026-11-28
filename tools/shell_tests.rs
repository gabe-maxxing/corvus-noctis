#[path = "../src/calc.rs"] mod calc;
#[path = "../src/shell.rs"] mod shell;
use std::sync::Mutex;
static DRAW: Mutex<Vec<(usize,usize,usize,usize,u32)>> = Mutex::new(Vec::new());
fn draw(effect: shell::platform::Effect) { if let shell::platform::Effect::Draw(x,y,w,h,c) = effect { DRAW.lock().unwrap().push((x,y,w,h,c)); } }
static OUTPUT: Mutex<String> = Mutex::new(String::new());
fn print(text: &str) { OUTPUT.lock().unwrap().push_str(text); }
fn take() -> String { std::mem::take(&mut *OUTPUT.lock().unwrap()) }
fn input(shell: &mut shell::Shell, bytes: &[u8]) { for b in bytes { shell.feed(*b); } }

#[test]
fn shell_contract() {
    shell::banner(); assert!(!take().is_empty());
    let mut s = shell::Shell::new();
    s.run_as_typed("dio"); assert!(take().ends_with("diogenes> "));
    input(&mut s, b"what is virtue?\r\n");
    assert!(take().ends_with("\x1eDIO what is virtue?\n"));
    input(&mut s, b"\x1eLive plainly.\x1f");
    assert_eq!(take(), "Live plainly.\ndiogenes> "); assert!(s.dio_online);
    s.run_as_typed("exit"); assert!(take().ends_with("corvus> "));
    s.run_as_typed("? why"); assert!(take().ends_with("\x1eDIO why\n"));
    input(&mut s, b"\x03"); assert_eq!(take(), "^C\ncorvus> ");
    input(&mut s, b"\x1eecho late reply\x1f"); assert_eq!(take(), "");
    s.run_as_typed("dio time"); take(); s.tick(45_000);
    assert!(take().contains("timed out")); assert!(!s.dio_online);
    input(&mut s, b"\x1elate timeout\x1f"); assert_eq!(take(), "");
    s.run_as_typed("dio hello"); take();
    input(&mut s, b"\x1eDiogenes offline: install Ollama\x1f");
    assert!(take().contains("install Ollama")); assert!(!s.dio_online);
    s.run_as_typed("calc 6*7"); assert!(take().contains("42\n"));
    s.run_as_typed("help"); assert!(take().contains("help  about"));
    s.run_as_typed("hlep"); let out = take();
    assert!(out.contains("Did you mean `help`?")); assert!(!out.contains("Not technical?"));
    s.run_as_typed("wut"); assert!(take().contains("Not technical? Type `dio`"));
    s.run_as_typed("help"); take();
    s.run_as_typed("oops"); assert!(!take().contains("Not technical?"));
    s.run_as_typed("echo remembered"); take();
    input(&mut s, b"\x1b[A\r"); assert!(take().contains("remembered\n"));
    input(&mut s, b"echo draft\x1b[A\x1b[B\r"); assert!(take().contains("draft\n"));
    input(&mut s, b"ec\tcompleted\r"); assert!(take().contains("completed\n"));
    input(&mut s, b"h\t"); let out = take(); assert!(out.contains("help") && out.contains("history"));
    input(&mut s, b"\x03"); take();
    for n in 0..20 { s.run_as_typed(&format!("echo slot{n}")); take(); }
    s.run_as_typed("history"); let out = take();
    assert!(!out.contains("echo slot0\n")); assert!(out.contains("echo slot19\n"));

    s.tick(100_000); s.run_as_typed("uptime"); assert!(take().contains("100000 ms"));
    s.run_as_typed("mem"); assert!(take().contains("Free RAM is not tracked"));
    s.run_as_typed("color 15"); assert!(take().contains("\x1b[97m"));
    s.run_as_typed("color 16"); assert!(take().contains("usage: color"));
    s.run_as_typed("repeat 3 echo ping"); assert_eq!(take().matches("ping\n").count(), 4);
    s.run_as_typed("repeat 32 repeat 32 help"); assert!(take().contains("no nested repeat"));
    s.run_as_typed("sleep 100"); assert!(!take().ends_with("corvus> "));
    s.tick(100_099); assert_eq!(take(), "");
    s.tick(100_100); assert_eq!(take(), "corvus> ");
    s.run_as_typed("sleep 60000"); take(); input(&mut s, b"\x03");
    assert_eq!(take(), "^C\ncorvus> "); s.tick(200_000); assert_eq!(take(), "");
    s.run_as_typed("sleep 60001"); assert!(take().contains("usage: sleep"));
    s.run_as_typed("lantern"); assert!(take().contains("DIOGENES"));
    s.run_as_typed("banner noctis"); assert!(take().contains("noctis\n"));
    s.run_as_typed("logo"); assert!(take().contains("C O R V U S"));

    s.graphics = draw;
    s.run_as_typed("\"caw\";"); assert!(take().contains("caw\n"));
    s.run_as_typed("Help;"); assert!(take().contains("help  about"));
    s.run_as_typed("1+2*3"); assert!(take().contains("7\n"));
    s.run_as_typed("let x = 9; x * 2"); assert!(take().contains("18\n"));
    s.run_as_typed("let message = \"plain\"; message;"); assert!(take().contains("plain\n"));
    s.run_as_typed("if (x == 9) { \"yes\"; } else { 1/0; }"); assert!(!take().contains("division by zero"));
    s.run_as_typed("0 && (1/0); 1 || (1/0)"); assert!(!take().contains("division by zero"));
    s.run_as_typed("i=0; while(i<5){Draw(i*20,0,15,15,14); i=i+1}");
    assert!(!take().contains("CrowC:")); assert_eq!(DRAW.lock().unwrap().len(),5);
    assert_eq!(DRAW.lock().unwrap()[4],(80,0,15,15,14));
    s.run_as_typed("Draw(790,590,1000,1000)"); assert!(!take().contains("CrowC:"));
    s.run_as_typed("while(1){}"); assert!(take().contains("step limit reached"));
    s.run_as_typed("1/0"); assert!(take().contains("division by zero"));
    s.run_as_typed("while(0){"); assert!(take().ends_with(".. "));
    s.run_as_typed("1/0;"); assert!(take().ends_with(".. "));
    s.run_as_typed("}"); assert!(!take().contains("division by zero"));
    s.run_as_typed("if(1){"); take(); input(&mut s,b"\x03"); assert!(take().ends_with("corvus> "));
    s.run_as_typed("Reset;"); take(); s.run_as_typed("x"); assert!(take().contains("isn't a command"));
    for n in 0..64 { s.run_as_typed(&format!("v{n}=1")); assert!(!take().contains("CrowC:")); }
    s.run_as_typed("overflow=1"); assert!(take().contains("64 variables"));
    s.run_as_typed("Reset;"); take();
    s.run_as_typed(&format!("{}1{}", "(".repeat(40), ")".repeat(40))); assert!(take().contains("nesting too deep"));

    let alphabet = b"abcletifwh0129 +-*/%(){};=<>!&|\"";
    let mut seed = 7u32;
    for _ in 0..512 {
        let mut probe = shell::Shell::new();
        let mut source = String::new();
        for _ in 0..80 { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); source.push(alphabet[seed as usize % alphabet.len()] as char); }
        probe.run_as_typed(&source); take();
    }

    s.run_as_typed("dio"); take(); s.action("help"); let out = take();
    assert!(out.contains("help  about") && out.ends_with("corvus> "));

    input(&mut s,b"\x1eDIO_STATUS ready\x1f"); assert!(s.dio_online); assert_eq!(take(), "");
    s.run_as_typed("dio why"); take(); input(&mut s,b"\x1eDIO_STATUS offline\x1f");
    assert!(!s.dio_online); assert_eq!(take(), "");
    input(&mut s,b"\x1ethe answer\x1f"); assert!(take().contains("the answer"));

    use shell::nest::{count, Unit};
    for unit in [Unit::Display, Unit::Pointer, Unit::Serial] { count(unit); }
    s.run_as_typed("nest"); let list = take();
    assert!(list.contains("> shell") && list.contains("tablet  1 ticks"));
    assert!(!list.ends_with("corvus> "));
    assert!(matches!(s.nest.hit(150,160), Some(shell::nest::Action::Open(1))));
    assert!(s.nest.hit(790,160).is_none());
    input(&mut s, b"\n\x1b[B\x1b[B\r\n");
    let detail = take();
    assert!(detail.contains("tablet\nWHAT") && detail.contains("\nWHY") && detail.contains("\nSTOP"));
    input(&mut s, b"\x1b"); s.tick(200_100);
    assert!(take().contains("> tablet"));
    input(&mut s, b"qcalc 6*7\r");
    assert!(take().ends_with("42\ncorvus> "));

    s.run_as_typed("nest"); let list = take(); assert!(list.contains("\x1eNEST LIST 2\n"));
    input(&mut s,b"\x1eNEST_LIST 1\n9.0 1.0 stale\x1f");
    assert_eq!(take(), "");
    input(&mut s,b"\x1eNEST_LIST 2\n3.5 1.0 QEMULauncher\nbroken\x1f");
    assert_eq!(s.nest.len(), 6); assert_eq!(take(), "");
    input(&mut s,b"\x1eNEST_LIST 2\n3.5 1.0 QEMULauncher\n1.1 0.2 Google Chrome Helper (Renderer)\x1f");
    assert!(take().contains("3.5% / 1.0%"));
    for _ in 0..6 { input(&mut s,b"\x1b[B"); take(); }
    input(&mut s,b"\r"); let detail = take();
    assert!(detail.contains("QEMULauncher\nWHAT  QEMU running a virtual machine. Probably Corvus OS, so: me."));
    assert!(!detail.contains("\x1eNEST"));
    input(&mut s,b"q\x1b[B\r"); assert!(take().contains("One Chrome tab or extension."));
    input(&mut s,b"qq"); take();

    s.run_as_typed("nest"); take();
    input(&mut s,b"\x1eNEST_LIST 3\n8.0 0.3 unfamiliar worker\x1f"); take();
    s.nest_action(shell::nest::Action::Open(6));
    assert!(take().contains("\x1eNEST GUESS 1 unfamiliar worker\tCPU 8.0%, memory 0.3%\n"));
    input(&mut s,b"\x1eNEST_GUESS 1\nWHAT: A worker.\nWHY: CPU cycles.\nSTOP: Work may pause.\x1f");
    let guessed = take(); assert!(guessed.contains("(AI guess)") && guessed.contains("WHAT  A worker."));
    input(&mut s,b"\r"); let followup = take();
    assert!(followup.contains("NEST MORE 2 unfamiliar worker\t(AI guess) WHAT: A worker. WHY: CPU cycles. STOP: Work may pause."));
    input(&mut s,b"q\x1eNEST_MORE 2\nlate\x1f"); assert!(!take().contains("late"));
    input(&mut s,b"q\r"); take();
    let invalid = format!("\x1eNEST_GUESS 3\nWHAT: {}\nWHY: busy\nSTOP: pause\x1f", "word ".repeat(21));
    input(&mut s,invalid.as_bytes()); let offline = take();
    assert!(offline.contains("unknown, ask dio") && !offline.contains("(AI guess)"));
    input(&mut s,b"q\r"); take(); s.tick(300_000);
    assert!(take().contains("unknown, ask dio"));
    input(&mut s,b"qq"); take();

    s.run_as_typed("nest"); take();
    let rows = (0..15).map(|n| format!("1.0 0.9 host-{n}")).collect::<Vec<_>>().join("\n");
    // A clipped serial frame cannot install a partial snapshot.
    let overflow = format!("\x1eNEST_LIST 4\n{}{}junk\x1f", rows, " ".repeat(2048));
    input(&mut s, overflow.as_bytes()); assert_eq!(s.nest.len(), 6);
    input(&mut s, format!("\x1eNEST_LIST 4\n{rows}\x1f").as_bytes()); take();
    assert_eq!(s.nest.len(), 21);
    for _ in 0..2 {
        let next = s.nest.hit(700,550).unwrap();
        s.nest_action(next); take();
    }
    input(&mut s,b"\x1b[B\x1b[B\x1b[B\x1b[B\x1b[B");
    assert!(take().contains("> host-14"));
    let previous = s.nest.hit(525,550).unwrap();
    s.nest_action(previous); assert!(take().contains("> host-2"));
    input(&mut s,b"\r\x1bq"); assert!(take().ends_with("corvus> "));
    s.run_as_typed("nest"); take();
    input(&mut s,b"\x1eNEST_LIST 5\n9.9 0.1 zebra\n100.0 0.1 alpha\x1f"); take();
    input(&mut s,b"\x1eNEST_ENV 5\n12777 5\x1f"); assert!(take().contains("03:32  Battery 5%"));
    input(&mut s,b"\x1eNEST_ENV 4\n100 99\x1f"); assert_eq!(s.nest.battery, Some(5));
    s.tick(303_000); assert_eq!(s.nest.host_minute(), Some(213)); take();
    input(&mut s,b"s"); assert_eq!(s.nest.name(0), "alpha"); assert_eq!(s.nest.sort_button(), "Sort CPU");
    let button = s.nest.hit(390,550).unwrap(); s.nest_action(button);
    assert_eq!((s.nest.name(0),s.nest.name(1)), ("alpha","zebra"));
    input(&mut s,b"d"); assert!(take().contains("NEST MORE"));
    input(&mut s,b"qqq"); take();

    use shell::nest::{eggs::Scene, Action};
    s.run_as_typed("kill corvus"); assert!(take().contains("You can't kill a crow. It remembers your face."));
    s.run_as_typed("caw"); assert!(take().lines().count() >= 3);
    s.run_as_typed("nest --help"); let help = take();
    assert!(help.contains("d ask dio") && !help.contains("lantern") && !help.contains("MURDER"));
    s.run_as_typed("nest --lantern"); assert!(take().contains("I am looking for a man."));
    input(&mut s, b"\x1eNEST_LIST 6\n80.0 0.1 QEMULauncher\n8.0 1.0 harrie\n6.0 1.0 whitney\n4.0 0.1 cargo\n2.0 0.5 kernel_task\n1.0 0.2 rustc\x1f"); take();
    assert!(s.nest.dim(7) && !s.nest.dim(8));
    assert_eq!(s.nest.row_note(9), "(building me)"); assert_eq!(s.nest.row_note(11), "(building me)");
    s.nest_action(Action::Open(7)); take(); input(&mut s,b"q"); assert!(take().contains("U・ᴥ・U  woof. hotspot secured."));
    input(&mut s,b"\x1b[B"); assert!(take().contains("Whitney doesn't sleep."));
    s.nest_action(Action::Open(10)); take(); input(&mut s,b"d"); assert!(take().contains("Stand out of my light."));
    input(&mut s,b"qq"); take();
    s.nest_action(Action::Open(6)); assert!(take().contains("That's me.")); assert_eq!(s.nest.scene().0,Scene::Blink);
    let konami = b"\x1b[A\x1b[A\x1b[B\x1b[B\x1b[D\x1b[C\x1b[D\x1b[Cba";
    input(&mut s,konami); let flock=take(); assert_eq!(flock.matches("(o)> ").count(),8); assert!(flock.contains("MURDER MODE"));
    input(&mut s,b"\x1b"); s.tick(303_100); assert_eq!(s.nest.scene().0,Scene::Still); take();
    input(&mut s,b"???????"); assert!(take().contains("philosophy: Diogenes, unpaid"));
    s.tick(305_000); assert_eq!(s.nest.scene().0,Scene::Still); take();
    s.tick(363_101); assert_eq!(s.nest.scene().0,Scene::Peck); assert!(take().contains("peck, peck"));
    input(&mut s,b"x"); assert_eq!(s.nest.scene().0,Scene::Still); take();
    input(&mut s,b"s"); take(); input(&mut s,b"\x1eNEST_ENV 6\n12779 5\x1f");
    assert!(take().contains("THE NEST IS COLD")); assert_eq!(s.nest.name(0),"QEMULauncher");
    assert_eq!(s.nest.footer(),"Feed the crow. Or close the top 3.");
    s.tick(364_101); assert_eq!(s.nest.footer(),"caw."); take();
    s.tick(424_101); assert_ne!(s.nest.footer(),"caw."); take();
    input(&mut s,b"q"); assert!(take().ends_with("corvus> "));

}

#[test]
fn longest_known_process_prefix() {
    use shell::nest_kb::lookup;
    assert_eq!(lookup("/usr/local/bin/GOOGLE chrome HELPER (gpu) 2").unwrap().name, "Google Chrome Helper (GPU)");
    assert_eq!(lookup("mDs_Stores-extra").unwrap().name, "mds_stores");
    assert_eq!(lookup("CoM.Apple.Virtualization.VirtualMachine").unwrap().name, "Virtual Machine Service");
    assert_eq!(lookup("harrie-hotspot").unwrap().name, "harrie");
    assert!(lookup("new-🪺").is_none());
}
