# GitLite object and index formats

Object files are stored under objects/first-two-hex/remaining-hex. Their bytes contain an ASCII kind/length header, a newline and exact payload. The identifier is a 64-bit FNV-1a digest of a kind/length/NUL prefix and payload. Reads validate the declared length and recompute the identifier.

The staging index begins with GITLITE-INDEX-V1. Each subsequent line contains a hex-encoded relative path, a space and a blob object ID. Paths are decoded and checked against absolute paths, parent traversal and platform-specific backslashes. Index updates use a temporary file and rename.

A commit payload records its parent object ID, a hex-encoded message and sorted path/blob pairs. HEAD names refs/heads/main; a commit writes a temporary ref file and renames it into place.

FNV-1a is collision-prone compared with cryptographic hashes. It is used solely to teach content-addressed storage mechanics. Never use this format for security decisions or interchange with Git.
