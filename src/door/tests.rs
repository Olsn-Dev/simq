use super::store::MemoryDoor;
use super::*;

const FAST: Kdf = Kdf {
    m: 8 * 1024,
    t: 1,
    p: 1,
};
const DOOR: &str = "lag/simq-door";
const KEY: &str = "lag/simq-data:github_pat_forsta_nyckeln";

fn run<F: std::future::Future>(future: F) -> F::Output {
    pollster::block_on(future)
}

fn request(name: &str, email: &str, password: &str) -> JoinRequest {
    make_join_request_with(DOOR, name, email, password, FAST).unwrap()
}

#[test]
fn a_whole_server_from_creation_to_a_new_key() {
    let door = MemoryDoor::default();
    let admin = request("Admin", "admin@lag.se", "admins långa lösenord");
    run(create_server(&door, "Lag Racing", KEY, &admin, 1)).unwrap();
    // A second server in the same repository is refused.
    assert!(run(create_server(&door, "Igen", KEY, &admin, 2)).is_err());

    // The public door shows no names, addresses or keys.
    for (path, bytes) in door.0.borrow().iter() {
        let text = String::from_utf8_lossy(bytes);
        for secret in ["admin@lag.se", "Admin\"", "github_pat", "admins långa"] {
            assert!(!text.contains(secret), "{path} shows {secret}");
        }
    }

    // The admin logs in, and so can no one else yet.
    let session = run(login(&door, DOOR, "Admin@Lag.se", "admins långa lösenord")).unwrap();
    assert_eq!(
        (
            session.team_key.as_str(),
            session.role,
            session.name.as_str()
        ),
        (KEY, Role::Admin, "Admin")
    );
    assert_eq!(session.server_name, "Lag Racing");
    assert!(run(login(&door, DOOR, "admin@lag.se", "fel lösenord här")).is_err());
    assert!(run(login(&door, DOOR, "anna@lag.se", "annas långa lösenord")).is_err());

    // Anna asks to join and the admin lets her in.
    let code = request("Anna", "anna@lag.se", "annas långa lösenord").to_code();
    assert!(code.starts_with("simq-join:"));
    assert!(!code.contains("långa"));
    let anna = run(approve(&door, DOOR, KEY, &code, 3)).unwrap();
    assert_eq!((anna.name.as_str(), anna.role), ("Anna", Role::Member));
    let session = run(login(&door, DOOR, "anna@lag.se", "annas långa lösenord")).unwrap();
    assert_eq!(
        (session.team_key.as_str(), session.role),
        (KEY, Role::Member)
    );

    // The admin sees both by name.
    let list = run(members(&door, DOOR, KEY)).unwrap();
    assert_eq!(
        list.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
        ["Admin", "Anna"]
    );
    assert_eq!(list[1].email, "anna@lag.se");

    // A request for another server, or a broken code, is refused.
    let other = make_join_request_with("annat/door", "Bo", "bo@lag.se", "bos långa lösenord", FAST)
        .unwrap();
    assert!(run(approve(&door, DOOR, KEY, &other.to_code(), 4)).is_err());
    assert!(run(approve(&door, DOOR, KEY, "simq-join:trasig", 4)).is_err());
    let mut forged = request("Bo", "bo@lag.se", "bos långa lösenord");
    forged.email = "admin@lag.se".to_string();
    assert!(
        run(approve(&door, DOOR, KEY, &forged.to_code(), 4)).is_err(),
        "id must match the address"
    );

    // Anna is removed and the key changed: the admin and no one else gets the new one.
    run(remove(&door, &anna.id)).unwrap();
    assert!(run(login(&door, DOOR, "anna@lag.se", "annas långa lösenord")).is_err());
    let new_key = "lag/simq-data:github_pat_andra_nyckeln";
    assert!(run(change_key(
        &door,
        DOOR,
        KEY,
        "annat/repo:github_pat_x123456"
    ))
    .is_err());
    assert_eq!(run(change_key(&door, DOOR, KEY, new_key)).unwrap(), 1);
    let session = run(login(&door, DOOR, "admin@lag.se", "admins långa lösenord")).unwrap();
    assert_eq!(session.team_key, new_key);
    assert_eq!(run(members(&door, DOOR, new_key)).unwrap()[0].name, "Admin");
}

#[test]
fn join_requests_check_what_they_are_given() {
    assert!(
        make_join_request_with("", "Anna", "anna@lag.se", "annas långa lösenord", FAST).is_err()
    );
    assert!(
        make_join_request_with(DOOR, " ", "anna@lag.se", "annas långa lösenord", FAST).is_err()
    );
    assert!(make_join_request_with(DOOR, "Anna", "anna", "annas långa lösenord", FAST).is_err());
    assert!(make_join_request_with(DOOR, "Anna", "anna@lag.se", "kort", FAST).is_err());
    let request = request("Anna", "Anna@Lag.se ", "annas långa lösenord");
    assert_eq!(request.email, "anna@lag.se");
    // Spaces and line breaks from a chat do not matter.
    let code = request.to_code();
    let wrapped = format!("  {}\n{}  ", &code[..20], &code[20..]);
    assert_eq!(JoinRequest::from_code(&wrapped).unwrap(), request);
}

#[test]
fn a_box_moved_to_another_member_does_not_open() {
    let door = MemoryDoor::default();
    let admin = request("Admin", "admin@lag.se", "admins långa lösenord");
    run(create_server(&door, "Lag", KEY, &admin, 1)).unwrap();
    // Someone with write access copies the admin's box to Mallory's place.
    let mallory = request("Mallory", "mallory@lag.se", "mallorys långa lösen");
    let admin_box = door
        .0
        .borrow()
        .get(&format!("members/{}.json", admin.id))
        .cloned()
        .unwrap();
    let mut moved: Member = serde_json::from_slice(&admin_box).unwrap();
    moved.id = mallory.id.clone();
    door.0.borrow_mut().insert(
        format!("members/{}.json", mallory.id),
        serde_json::to_vec(&moved).unwrap(),
    );
    assert!(run(login(&door, DOOR, "mallory@lag.se", "mallorys långa lösen")).is_err());
}

/// Prints a join code, for trying the app by hand:
/// `SIMQ_DOOR=… SIMQ_NAME=… SIMQ_EMAIL=… SIMQ_PASSWORD=… cargo test --release print_join_code -- --ignored --nocapture`
#[test]
#[ignore]
fn print_join_code() {
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let request = make_join_request(
        &var("SIMQ_DOOR"),
        &var("SIMQ_NAME"),
        &var("SIMQ_EMAIL"),
        &var("SIMQ_PASSWORD"),
    )
    .unwrap();
    println!("CODE {}", request.to_code());
}

/// Lets a join request in, for trying the app by hand against a test API:
/// `SIMQ_API_BASE=http://localhost:8787 SIMQ_DOOR=… SIMQ_KEY=… SIMQ_CODE=… cargo test approve_by_hand -- --ignored --nocapture`
#[test]
#[ignore]
fn approve_by_hand() {
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let key = var("SIMQ_KEY");
    let store = super::store::GithubDoor {
        repo: var("SIMQ_DOOR"),
        token: key.split_once(':').map(|(_, t)| t.to_string()),
    };
    let member = run(approve(
        &store,
        &var("SIMQ_DOOR"),
        &key,
        &var("SIMQ_CODE"),
        1,
    ))
    .unwrap();
    println!("APPROVED {}", member.name);
    for m in run(members(&store, &var("SIMQ_DOOR"), &key)).unwrap() {
        println!("MEMBER {}", describe(&m));
    }
}
