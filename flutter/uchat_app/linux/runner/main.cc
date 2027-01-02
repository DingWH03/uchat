#include "my_application.h"

#include <cstdlib>

int main(int argc, char** argv) {
  // Flutter Linux engine embeds libunwind symbols that can interpose on Rust
  // std backtrace capture (anyhow error construction) and crash with SIGSEGV.
  // Disable Rust backtrace capture in the GUI process to keep error paths safe.
  setenv("RUST_BACKTRACE", "0", 1);
  setenv("RUST_LIB_BACKTRACE", "0", 1);

  g_autoptr(MyApplication) app = my_application_new();
  return g_application_run(G_APPLICATION(app), argc, argv);
}
