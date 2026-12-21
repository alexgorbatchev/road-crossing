# Road Crossing · Recording measurements

The 720 × 1,280 recording contains 1,282 frames at 30 fps. Frame numbers start at zero. Time in seconds equals frame number divided by 30. The picture ends at 42.733 s. Audio runs to 42.748 s. All observations use the original recording. The [gameplay design](../gameplay.md) specifies the rules to playtest.

The clearest timing references are the 267 ms between successive moves in rapid bursts and the 1.30–1.47 s between the first visible track warning and train entry. Perspective changes the number of pixels a tile occupies. Vehicle speeds below are in picture coordinates. The level speeds in the design use world tiles per second. The recording does not establish a speed curve by level.

## Motion and scale

The projected lanes slope down to the right. Among 10,731 long line detections in the lane-angle band, the median rise is 0.266 px per horizontal pixel, or 14.9°. The middle 80% span 0.254–0.274. A forward step near the bottom moves about 22–25 px right and 41–45 px up relative to the ground. Adjacent rows therefore intersect a common vertical line about 50–54 px apart. These are picture distances, subject to perspective.

At frame 1,020, the visible widths of the cyan compact, orange car and green car are approximately 100, 145 and 160 px. The moving truck is clipped there. A whole truck at 35 s spans about 220 px. At frame 840 short and long logs span roughly 145 and 215 px. The standing bird near frame 728 is about 35–40 px wide and 55–65 px tall. These estimates include visible bodywork and exclude shadows. Collision extents cannot be read off silhouettes.

## Character and camera

- At frames 730, 738, 746 and 754 the character starts successive moves. Frames 783, 791 and 799 show another rapid sequence. Eight frames per move gives 267 ms between starts or 3.75 moves/s during those bursts. A typical rise reaches its highest visible point around frame four or five, followed by settling around frame seven or eight. The head marker mixes forward travel, body animation and height. The exact time off the ground remains uncertain.
- Pauses matter. The interval from frame 799 to 818 is 633 ms. From 324 to 343 and 343 to 362 it is also about 633 ms. The demonstration shows a range of delays and cannot establish an input cooldown.
- During 24–25 s, terrain moves left 25.3 px and down 52.3 px. During 26–27 s it moves left 70.5 px and down 132.9 px. During 33–35 s it averages left 23.5 px and down 47.5 px per second. During 18–22.67 s the ground is nearly stationary despite moving traffic. The camera eases and lags the character. There is no single constant scroll speed.
- At frames 97–102 (3.23–3.40 s) the red car overlaps the bird, white particles appear and the body flattens. Traffic continues. Frames 479–481 show a separate sharp scene displacement. Occlusion prevents assigning a precise collision instant there.
- The large title is nearly stationary around frames 164–236 and 590–661, about 2.4 s apiece. Dark transitions occur at frames 262–277 and 684–702, about 14.1 s apart. These are two observed transitions, insufficient to infer a universal reset timer.

## Object tracking

Numbers are rounded horizontal components in source pixels per second, relative to terrain. Positive means right. Multiply the absolute value by about 1.035 for speed along a lane. The frame windows identify observations and can overlap for the same object.

| Object | Frames | Horizontal px/s |
|---|---:|---:|
| Blue car | 1–25 | −141 |
| Blue car | 5–38 | −148 |
| Cyan car | 26–55 | −192 |
| Red car | 5–55 | −162 |
| Cyan car | 528–566 | +104 |
| Blue car | 528–582 | −109 |
| Red-cab truck | 1005–1045 | +177 |
| Orange car | 995–1033 | −135 |
| Cyan car | 995–1025 | −208 |
| Green car | 995–1045 | +160 |
| Yellow taxi | 995–1045 | −193 |
| Upper log | 1–20 | +84 |
| Lower log | 10–50 | −178 |
| Log | 528–576 | −95 |
| Short log | 820–860 | −80 |
| Long log | 820–860 | +144 |
| Logs in adjacent rows | 1000–1040 and 1000–1037 | −115 and +187 |

Tracking two ends of a short log gives −80 and −80 px/s near frame 840. Three green floating pads in separate samples stay within a few px/s of the ground. Their movement on screen comes mainly from scrolling. This does not prove which surfaces support the player.

Matching appearances at a terrain-fixed gate gives gaps of 47 frames (1.57 s) for cyan traffic at frames 30 and 77, 84 frames (2.80 s) for blue traffic at 30 and 114, and 76 then 82 frames (2.53 and 2.73 s) for similar orange traffic at 1020, 1096 and 1178. These are visible headways. A matching object may be separated by vehicles of another appearance. Neither generation times nor the offscreen spacing distribution are visible.

## Rail crossings

| Direction | First–last visible frame | First visible time | Red track cue, approximate frames | Warning lead |
|---|---:|---:|---:|---:|
| Right | 740–761 | 24.67 s | Already visible near the transition | Incomplete |
| Left | 799–821 | 26.63 s | 760–790 | 1.30 s |
| Right | 865–888 | 28.83 s | 822–857 | 1.43 s |
| Right | 897–919 | 29.90 s | 853–889 | 1.47 s |
| Left | 912–934 | 30.40 s | 869–904 | 1.43 s |
| Left | about 1224–1244 | 40.80 s | Lower edge obscured | Incomplete |

For the middle four passes the visible train lasts 23–24 frames, roughly 0.77–0.80 s. Two trains overlap at frames 912–919. A leading edge covers the image width in roughly six frames (0.20 s), while the rest of the train continues past. Matching details across frames gives roughly 110–120 horizontal px/frame, about 3,300–3,600 px/s. Motion blur and identical windows make this less precise than road tracking. The measured red glow fades around 7–9 frames before entry. The light on the post is a separate visual feature.

## Sound

Stereo audio was downmixed to mono for analysis at 44.1 kHz, 1,470 samples per picture frame. The 2–10 kHz band rises by 4.4 dB across frame 99 and 9.8 dB across frame 479 when comparing 300 ms on each side. A strong high-frequency transient peaks near 16.06 s. The recording also contains unrelated sounds. Across the first five train entries, the same band changes by −0.6, +1.2, 0.0, +1.4 and −1.6 dB. The sixth overlaps other action. No consistent isolated train or hop sound can be attributed from these comparisons. The mix cannot establish cue latency, pitch or clean samples.

## Reading the frame table

Each row in the [frame table](frame-measurements.csv) covers one picture frame. Displacements are changes from the preceding frame. Right and down are positive. Frame zero has no predecessor, so its change fields are zero. The table contains aggregate motion and sound measurements. The object tracks and cue timings above come from separate observations.

| Column | Meaning |
| --- | --- |
| `frame`, `seconds` | Zero-based frame number and presentation time in seconds |
| `hud_dx_px`, `hud_dy_px` | Horizontal and vertical movement of the fixed overlay in pixels, used to estimate shake |
| `terrain_dx_px`, `terrain_dy_px` | Terrain displacement in pixels after removing shake |
| `row_intercept_delta_px` | Median change in the lane intercept `y − 0.26x`, reducing the influence of travel along a lane |
| `green_feature_count` | Number of green terrain features used to estimate motion |
| `central_gray_mean`, `central_gray_change` | Central brightness and mean absolute change on an 8-bit gray scale |
| `mono_rms_dbfs` | Root mean square level of the corresponding 1,470 mono samples in decibels relative to full scale |

For example, frame 720 starts at 24 s and frame 750 starts at 25 s. Sum the terrain columns from frames 721 through 750 inclusive to recover the one-second displacement. Use the difference between frame numbers for elapsed time. Include both ends when counting visible frames.

## Method and limits

Sparse optical flow tracks corners between successive frames. Median motion in the fixed overlay estimates camera shake. Green terrain anchors estimate world scrolling after subtracting that shake. Abrupt transitions, blur, overlays and low feature counts make individual frames unreliable.

Local template matches tracked distinctive details over multiple frames. Linear fits use displacement after terrain subtraction. Examples with obvious template jumps or large residuals were excluded. Fixed scenery in representative windows showed residual horizontal drift of about 1–4 px/s. Allow several px/s for clear tracks and more near glare. Time resolution is 33 ms, with about one or two frames of uncertainty at partially visible boundaries.

The clip does not expose touch events, score awards, actual hitboxes, the random generator, saved scores or player-controlled pause and restart. The two header values stay at 317 and 123. The footage demonstrates a collision response but cannot settle the rules applied to a live run.
