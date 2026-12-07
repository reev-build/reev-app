# Self-test branch: the known-red classifier

**Never merge this branch.**

133b4663 is a deliberate red. It plants `panic!("selftest: ...")` at the top of
`services::tests::a_model_catalog_reaches_the_snapshot_with_its_reasoning_levels`, one of the two
names declared in `KNOWN_RED` in `.github/workflows/linux-gates.yml`, so the classification step has
a real declared red to classify.

It proved the step f1b89a8f moved: on run 47929505731 (rust-gates job 147013924718) the step printed
"### declared red: 2", classified the planted test as KNOWN RED with owner "models lane", reported the
other declared name as NOW GREEN, and did not print its missing-log line. Before the move it printed
only "the suite did not run" and exited 0, on a run whose suite had executed 4606 tests.

Re-run it by pushing a change to this branch and dispatching linux-gates on it; it is not wired to
any push trigger. Delete the branch when a later classifier change needs a fresh proof.
