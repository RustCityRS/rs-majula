// `sqlx::migrate!()` embeds the migrations at compile time but doesn't watch
// the folder: rebuild when a migration is added or changed, or a build could
// miss one the database already has.
//
// The hiscore tables differ by revision (2011 has 25 skills), so the build
// knows its revision too.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
    rs_ver::compile_target_revision();
}
