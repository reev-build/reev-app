# Gate baseline at 3b8daab5 - the twelve reds this tree already had

Frozen record. Measured once, from one run, and not to be edited to match a
later run. Read every subsequent gate result against this list as a SET
DIFFERENCE:

- a red name NOT in this list is new, and belongs to whatever is on top of 3b8daab5;
- a red name IN this list is old, and gets one line saying so, no more.

This list is not KNOWN_RED and must not be merged into it. KNOWN_RED declares
two services tests, and neither of them is among the nine below, while all nine
reds went undeclared. A declared list in that condition is decoration: it makes
a run green and stops describing the tree. Nothing here is accepted, skipped or
suppressed - the gate stays red on all twelve until each is fixed or is
deliberately declared with an owner and a reason.

## Source

- repo: reev-build/reev-app, ref batch-rb2
- run: 47619514920 (linux-gates, push), head 3b8daab5
- job: rust-gates, 2026-12-06
- every step 14-23 RAN in this run. That is the first head where the
  `if: always()` fix was exercised: step 13 failed and the nine suites behind
  it still executed instead of being skipped.

## Per-step result

| step | name | result | counts |
|---|---|---|---|
| 13 | cargo test | FAILURE | 2670 passed, 9 failed |
| 14 | cargo test reev-agent-tools | FAILURE | lib 570 passed, 2 failed; integration binaries green |
| 15 | cargo test reev-agent-tools without quickjs | FAILURE | 503 passed, 3 failed |
| 16 | cargo test data and safety crates | SUCCESS | |
| 17 | cargo test workflow and search crates | SUCCESS | |
| 18 | cargo test reev-context | SUCCESS | |
| 19 | cargo test android probe and smoke | SUCCESS | |
| 20 | crates with no tests | SUCCESS | |
| 21 | reev-android shipping config | SUCCESS | |
| 22 | reev-android default config | SUCCESS | |
| 23 | reev cli subcommands run | SUCCESS | |

## The nine from step 13

Printed by the gate's own "### NEW BREAK: failing and not on the declared red
list" block. Recorded exactly as printed, which is why six of them carry no
module path - the harness prints the bare test name for some binaries.

1. a_fully_quoted_find_query_searches_for_the_text_inside
2. bundled_skills_tests::a_reader_never_sees_a_half_seeded_tree
3. delete_purges_the_directory_and_the_listing
4. hamza_seat_fold_is_opt_in_and_unifies_both_seats
5. normalization_rules
6. one_row_per_name_and_the_shadowed_scope_is_named
7. overloaded_5xx_family_retries_with_longer_waits_for_overload
8. plugin_skills_flow_into_rpc_list
9. retries_529_then_succeeds_with_retry_after_and_backoff

## The three from steps 14 and 15

10. bash::tests::a_runaway_job_is_capped_on_disk_and_still_read_to_the_end
11. bash::tests::registry_list_tail_kill_notify
12. browser::tests::tests::executor_timeout_and_invalid_result_and_dispose

All three are red in CI and GREEN locally with the identical invocation
(`cargo test -p reev-agent-tools --lib --tests --features quickjs,auth`, exit 0
on this tree). They are not declared flaky. The divergence is unexplained and
is tracked as its own item.
