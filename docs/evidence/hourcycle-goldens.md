# App transcript goldens moved by the locale clock

`replyTimeLabel` now formats with intl for the context locale instead of MaterialLocalizations with a forced 12-hour clock, so the time text in the shipped transcript renders from a different formatter and the 15 app goldens that show a reply time move. Every frame was green before this change.

| frame | band (x0,y0,x1,y1) | differing px |
|---|---|---|
| session_transcript_body_ar_390x844.png | (377,1343,440,1369) | 691 |
| session_transcript_body_ar_412x915.png | (421,1343,484,1369) | 715 |
| session_transcript_body_ar_430x932.png | (457,1343,520,1369) | 715 |
| session_transcript_markdown_390x844.png | (359,1354,425,1370) | 708 |
| session_transcript_markdown_412x915.png | (359,1496,425,1512) | 708 |
| session_transcript_markdown_430x932.png | (359,1530,425,1546) | 703 |
| session_transcript_markdown_rtl_390x844.png | (377,1351,440,1377) | 691 |
| session_transcript_markdown_rtl_412x915.png | (421,1493,484,1519) | 691 |
| session_transcript_markdown_rtl_430x932.png | (457,1527,520,1553) | 715 |
| session_transcript_permission_390x844.png | (359,1142,425,1158) | 708 |
| session_transcript_permission_412x915.png | (359,1284,425,1300) | 703 |
| session_transcript_permission_430x932.png | (359,1318,425,1334) | 703 |
| session_transcript_permission_rtl_390x844.png | (377,1139,440,1165) | 691 |
| session_transcript_permission_rtl_412x915.png | (421,1281,484,1307) | 715 |
| session_transcript_permission_rtl_430x932.png | (457,1315,520,1341) | 715 |

15 frames.
