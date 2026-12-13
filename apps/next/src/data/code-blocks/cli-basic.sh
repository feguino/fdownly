# Basic download
fdownly add https://example.com/file.zip

# Custom output folder and 8 segments
fdownly add https://example.com/file.zip -o ~/Downloads -s 8

# List all downloads
fdownly list

# Pause / Resume
fdownly pause <id>
fdownly resume <id>

# See all options
fdownly --help