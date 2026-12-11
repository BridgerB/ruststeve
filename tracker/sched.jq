[.queue[] | select(.who == "tracker")] as $q
| ([.running[] | select(.who == "tracker") | .jobs] | add // 0) as $run
| "scheduler: \(.jobs_running) of \(.cap) jobs running, \(.queue | length) queued; tracker running \($run) jobs, queued \($q | length) requests (\([$q[].note | split(" ")[0]] | group_by(.) | map("\(.[0]) \(length)") | join(", ")))"
