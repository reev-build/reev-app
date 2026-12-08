# Goldens moved by the timeLabel-gate row

Every frame below was green before this change. `diff_px` counts pixels that differ at all. `band` is the bounding box of every differing pixel. `shift` is how far the transcript content below the band moved, measured by matching the frames with the band excluded; `resid` is the fraction of pixels still differing after that displacement, over the region between the band and the fixed footer (the composer area). `above` and `footer` record whether those two regions are pixel-identical.

| frame | size | diff_px | band (x0,y0,x1,y1) | shift | resid | above | footer |
|---|---|---|---|---|---|---|---|
| pane_ar_rtl_dark_states_390x844.png | 390x844 | 6000 | (1, 390, 380, 558) | -90 | 0.0 | True | True |
| pane_ar_rtl_dark_states_412x915.png | 412x915 | 6000 | (1, 390, 402, 558) | -90 | 0.0 | True | True |
| pane_ar_rtl_dark_states_430x932.png | 430x932 | 6000 | (1, 390, 420, 558) | -90 | 0.0 | True | True |
| pane_en_dark_states_390x844.png | 390x844 | 7842 | (9, 404, 387, 570) | -90 | 0.0 | True | True |
| pane_en_dark_states_412x915.png | 412x915 | 7842 | (9, 404, 409, 570) | -90 | 0.0 | True | True |
| pane_en_dark_states_430x932.png | 430x932 | 7842 | (9, 404, 427, 570) | -90 | 0.0 | True | True |
| composer_mention_ar_390x844.png | 390x844 | 27147 | (1, 195, 366, 441) | 0 | 0.0 | True | True |
| composer_mention_ar_412x915.png | 412x915 | 27147 | (1, 195, 388, 441) | 0 | 0.0 | True | True |
| composer_mention_ar_430x932.png | 430x932 | 27147 | (1, 195, 406, 441) | 0 | 0.0 | True | True |
| composer_mention_at_ar_390x844.png | 390x844 | 32393 | (1, 56, 380, 429) | 0 | 0.0 | True | True |
| composer_mention_at_ar_412x915.png | 412x915 | 27147 | (1, 195, 388, 441) | 0 | 0.0 | True | True |
| composer_mention_at_ar_430x932.png | 430x932 | 27147 | (1, 195, 406, 441) | 0 | 0.0 | True | True |
| composer_mention_at_en_390x844.png | 390x844 | 31350 | (9, 61, 387, 429) | 0 | 0.0 | True | True |
| composer_mention_at_en_412x915.png | 412x915 | 26018 | (22, 193, 409, 436) | 0 | 0.0 | True | True |
| composer_mention_at_en_430x932.png | 430x932 | 26018 | (22, 193, 427, 436) | 0 | 0.0 | True | True |
| composer_mention_dollar_ar_390x844.png | 390x844 | 27147 | (1, 195, 366, 441) | 0 | 0.0 | True | True |
| composer_mention_dollar_ar_412x915.png | 412x915 | 27147 | (1, 195, 388, 441) | 0 | 0.0 | True | True |
| composer_mention_dollar_ar_430x932.png | 430x932 | 27147 | (1, 195, 406, 441) | 0 | 0.0 | True | True |
| composer_mention_dollar_en_390x844.png | 390x844 | 26018 | (22, 193, 387, 436) | 0 | 0.0 | True | True |
| composer_mention_dollar_en_412x915.png | 412x915 | 26018 | (22, 193, 409, 436) | 0 | 0.0 | True | True |
| composer_mention_dollar_en_430x932.png | 430x932 | 26018 | (22, 193, 427, 436) | 0 | 0.0 | True | True |
| composer_mention_en_390x844.png | 390x844 | 26018 | (22, 193, 387, 436) | 0 | 0.0 | True | True |
| composer_mention_en_412x915.png | 412x915 | 26018 | (22, 193, 409, 436) | 0 | 0.0 | True | True |
| composer_mention_en_430x932.png | 430x932 | 26018 | (22, 193, 427, 436) | 0 | 0.0 | True | True |
| composer_mention_hash_ar_390x844.png | 390x844 | 27147 | (1, 195, 366, 441) | 0 | 0.0 | True | True |
| composer_mention_hash_ar_412x915.png | 412x915 | 27147 | (1, 195, 388, 441) | 0 | 0.0 | True | True |
| composer_mention_hash_ar_430x932.png | 430x932 | 27147 | (1, 195, 406, 441) | 0 | 0.0 | True | True |
| composer_mention_hash_en_390x844.png | 390x844 | 26018 | (22, 193, 387, 436) | 0 | 0.0 | True | True |
| composer_mention_hash_en_412x915.png | 412x915 | 26018 | (22, 193, 409, 436) | 0 | 0.0 | True | True |
| composer_mention_hash_en_430x932.png | 430x932 | 26018 | (22, 193, 427, 436) | 0 | 0.0 | True | True |
| composer_slash_ar_390x844.png | 390x844 | 32393 | (1, 56, 380, 429) | 0 | 0.0 | True | True |
| composer_slash_ar_412x915.png | 412x915 | 27147 | (1, 195, 388, 441) | 0 | 0.0 | True | True |
| composer_slash_ar_430x932.png | 430x932 | 27147 | (1, 195, 406, 441) | 0 | 0.0 | True | True |
| composer_slash_en_390x844.png | 390x844 | 31350 | (9, 61, 387, 429) | 0 | 0.0 | True | True |
| composer_slash_en_412x915.png | 412x915 | 26018 | (22, 193, 409, 436) | 0 | 0.0 | True | True |
| composer_slash_en_430x932.png | 430x932 | 26018 | (22, 193, 427, 436) | 0 | 0.0 | True | True |
| error_ar_390x844.png | 390x844 | 27152 | (1, 195, 366, 441) | 0 | 0.0 | True | True |
| error_ar_412x915.png | 412x915 | 27152 | (1, 195, 388, 441) | 0 | 0.0 | True | True |
| error_ar_430x932.png | 430x932 | 27152 | (1, 195, 406, 441) | 0 | 0.0 | True | True |
| error_en_390x844.png | 390x844 | 26022 | (22, 193, 387, 436) | 0 | 0.0 | True | True |
| error_en_412x915.png | 412x915 | 26022 | (22, 193, 409, 436) | 0 | 0.0 | True | True |
| error_en_430x932.png | 430x932 | 26022 | (22, 193, 427, 436) | 0 | 0.0 | True | True |
| offline_ar_390x844.png | 390x844 | 27152 | (1, 195, 366, 441) | 0 | 0.0 | True | True |
| offline_ar_412x915.png | 412x915 | 27152 | (1, 195, 388, 441) | 0 | 0.0 | True | True |
| offline_ar_430x932.png | 430x932 | 27152 | (1, 195, 406, 441) | 0 | 0.0 | True | True |
| offline_en_390x844.png | 390x844 | 26022 | (22, 193, 387, 436) | 0 | 0.0 | True | True |
| offline_en_412x915.png | 412x915 | 26022 | (22, 193, 409, 436) | 0 | 0.0 | True | True |
| offline_en_430x932.png | 430x932 | 26022 | (22, 193, 427, 436) | 0 | 0.0 | True | True |
| reconnecting_ar_390x844.png | 390x844 | 28132 | (1, 195, 374, 467) | 0 | 0.0 | True | True |
| reconnecting_ar_412x915.png | 412x915 | 28132 | (1, 195, 396, 467) | 0 | 0.0 | True | True |
| reconnecting_ar_430x932.png | 430x932 | 28132 | (1, 195, 414, 467) | 0 | 0.0 | True | True |
| reconnecting_en_390x844.png | 390x844 | 26846 | (17, 193, 387, 460) | 0 | 0.0 | True | True |
| reconnecting_en_412x915.png | 412x915 | 26846 | (17, 193, 409, 460) | 0 | 0.0 | True | True |
| reconnecting_en_430x932.png | 430x932 | 26846 | (17, 193, 427, 460) | 0 | 0.0 | True | True |

54 frames.

## Correction to the `shift` column
The 6 `pane_*_dark_states_*` frames (the "reply states" scene) were measured twice. The search above is bounded at -90 and clipped there, so its `-90` is an artifact, not a measurement. Measured directly, the transcript content below the removed bar in those frames is the old pixels translated up by exactly **44 px**:

    np.array_equal(old[top+44 : h], new[top : h-44])  ->  True for all three widths and both themes

so for those six the account is: nothing above the band changed, nothing below the transcript changed, and everything between is the old frame moved up 44 px. The other 48 frames have nothing below the new bar, which is why their shift is 0 with a residual of 0.0.

## The four 390-wide frames (composer_mention_at, composer_slash; en and ar)
The gate saw a second changed region near the top of these frames. Decoded, all four:

- The region is the transcript's own first rows. In every one of the four, the top block of differing rows matches the old master exactly at one shift with a residual of 0.0 - the same pixels, moved, nothing new drawn. The shift is 7 px in the English frames (rows y61-131) and 12 px in the Arabic ones (rows y56-132).
- Under it, the reply gains its bar (37 px at this width, against 44 px at 412 and 430), and the failed-send card below the bar is pushed down.
- The composer and its suggestion popup are not in the moved region at all: the bottom 160 rows of every frame are pixel-identical.

So each frame moved as one transcript re-layout when the bar added height at the narrowest width: above the bar the content sits higher (7 px en, 12 px ar), below it lower by the rest. That is the intended change - a reply gains its bar - and it is the same change that moves the other 50 frames. The residual the earlier single-shift account reported was an artifact of fitting one shift to a frame that reflows in two directions at that width.
