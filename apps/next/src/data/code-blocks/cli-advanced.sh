# Queue management
fdownly queue list
fdownly queue create "Videos" --color "#3b82f6" --max-concurrent 3
fdownly queue start <queue-id>

# Batch import
fdownly add url1 url2 url3 -q <queue-id>

# Probe URLs for file info
fdownly probe https://example.com/file1.zip https://example.com/file2.zip