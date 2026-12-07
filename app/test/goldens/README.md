# App goldens

Most of these files are recorded by widget tests that mount a scene at a fixed
size. A failure means the pixels moved. Before re-recording one, measure what
moved: a re-record without a stated band is indistinguishable from hiding a
regression.

## Accepted bands

### session_part4_dark_{ltr,rtl}, session_queue_dark_{ltr,rtl}, session_hook_banner_dark_{ltr,rtl}

Re-recorded when the session header gained its two targets: the folder button
was split out of the title and a `more` (ellipsis) action was added at the end
of the header strip. Reference `WorkspaceHeaderSections.tsx` @82a618d4.

Accepted band, measured against the previous master:

- one band only, rows 9..94 of 1688 (86 rows, 5.1% of the frame), at the top of
  the frame - the header strip
- 0.62% of pixels, 8103-8112 px depending on the scene
- LTR changes sit at x 310..736, RTL at x 43..469: the same strip, mirrored
- shift search over -30..+30 finds dy 0 (residual 0.33 against 2.04+ at +-1),
  so nothing moved vertically; the header simply draws one control more

If a failure in these scenes shows a band anywhere below row 100, it is a
different change - the dock, the composer or the transcript - and it needs its
own measurement before anyone re-records.
