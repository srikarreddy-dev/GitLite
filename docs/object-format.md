# GitLite object format

An object file is stored under objects/first-two-hex/remaining-hex. Its bytes are an ASCII header containing kind and payload length, followed by a newline and the exact payload. The identifier is a 64-bit FNV-1a digest of a Git-like kind/length/NUL prefix and payload. Reads validate the declared length and recompute the identifier.

A commit payload records a parent object ID, a hex-encoded message and sorted path/blob pairs. HEAD names refs/heads/main; a commit writes a temporary ref file and renames it into place. Blob objects are immutable and duplicate writes deduplicate by ID.

FNV-1a is collision-prone compared with cryptographic hashes. It is used solely to teach content-addressed storage mechanics. Never use this format for security decisions or interchange with Git.
