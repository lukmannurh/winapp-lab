# Security

Wine is not a sandbox. Do not run untrusted Windows binaries in
WinRun Lab, and do not treat the isolated prefix as a security
boundary. The prefix removes the `z:` drive mapping by default, but
a hostile app can still reach the network and the test user account.

Report a vulnerability in this project through GitHub private
vulnerability reporting on this repository. Include the command,
the host, and the smallest reproduction you have. Do not open a
public issue for a security problem.
