# App transcript goldens moved by the locale clock

`replyTimeLabel` now formats with intl for the context locale instead of MaterialLocalizations with a forced 12-hour clock, so the time text in the shipped transcript renders from a different formatter and the 15 app goldens that show a reply time move. Every frame was green before this change.

| frame | band (x0,y0,x1,y1) | differing px |
|---|---|---|
| session_transcript_body_ar_390x844.png | (377,1343,440,1369) | 715 |
| session_transcript_body_ar_412x915.png | (421,1343,484,1369) | 715 |
| session_transcript_body_ar_430x932.png | (457,1343,520,1369) | 715 |
| session_transcript_markdown_390x844.png | (359,1354,425,1370) | 703 |
| session_transcript_markdown_412x915.png | (359,1496,425,1512) | 703 |
| session_transcript_markdown_430x932.png | (359,1530,425,1546) | 703 |
| session_transcript_markdown_rtl_390x844.png | (377,1351,440,1377) | 715 |
| session_transcript_markdown_rtl_412x915.png | (421,1493,484,1519) | 715 |
| session_transcript_markdown_rtl_430x932.png | (457,1527,520,1553) | 715 |
| session_transcript_permission_390x844.png | (359,1142,425,1158) | 703 |
| session_transcript_permission_412x915.png | (359,1284,425,1300) | 703 |
| session_transcript_permission_430x932.png | (359,1318,425,1334) | 703 |
| session_transcript_permission_rtl_390x844.png | (377,1139,440,1165) | 715 |
| session_transcript_permission_rtl_412x915.png | (421,1281,484,1307) | 715 |
| session_transcript_permission_rtl_430x932.png | (457,1315,520,1341) | 715 |

15 frames.

## Correction to the differing-pixel counts

Seven of the fifteen counts above were wrong when this file was first written, and they are corrected here. The first pass was measured on the first re-record batch; the restore check then put the old masters back and a second re-record replaced them with the ones this commit carries, and the table was never re-measured against the second batch. So seven rows described images that no longer existed.

The tell is in the numbers themselves. Measured against the committed masters, the tree only ever moves 703 or 715 pixels across all fifteen frames, two values. The first pass reported four - 691, 703, 708 and 715 - and 691 appears nowhere in the independent decode, which is why this is a stale measurement rather than a table transcribed a row out of step. A row read off by one would still only produce values some frame makes.

Corrected rows, first pass -> independent decode: body_ar_390x844 691 -> 715; markdown_390x844 708 -> 703; markdown_412x915 708 -> 703; markdown_rtl_390x844 691 -> 715; markdown_rtl_412x915 691 -> 715; permission_390x844 708 -> 703; permission_rtl_390x844 691 -> 715. The other eight were exact and are untouched. The bands were right in all fifteen.

The rule this leaves behind: measure the masters that are actually committed, after the last re-record, never before it.
