// Disposable VM test double for checking the local executable adapter.
// This helper is excluded from the release and cannot open a case.
fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    std::fs::write("received.txt", args.join("\n")).unwrap();
}
