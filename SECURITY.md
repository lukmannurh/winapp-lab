# Security

Wine is not a sandbox. Do not run untrusted Windows binaries in
WinRun Lab, and do not treat the isolated prefix as a security
boundary. The prefix removes the `z:` drive mapping by default, but
a hostile app can still reach the network and the test user account.

Setup downloads the pinned Wine archive over HTTPS only. Redirects
must stay on HTTPS, the transfer stops after 30 minutes or 256 MB,
and the SHA-256 is verified before extraction. CI also scans the
tree for credential-shaped text.

Report a vulnerability in this project through GitHub private
vulnerability reporting on this repository. Include the command,
the host, and the smallest reproduction you have. Do not open a
public issue for a security problem.
