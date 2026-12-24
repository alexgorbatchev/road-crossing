// Codes are permanent. Requests, links and media files all refer to them.
export const title = "Road Crossing Glossary";
export const intro =
  "Use a name or code to ask for changes, like “Make S06 stay longer.” Each example lists what you can adjust.";
export const app = { name: "Road Crossing", href: "https://github.com/alexgorbatchev/road-crossing" };

// The part of the interface each example shows. Only its shape matters to the page.
export const size = { width: 240, height: 232 };

// The first letter of each code selects its group.
export const groups = {
  S: "Status",
  W: "Course",
  C: "Courier",
  M: "Menus",
  U: "Updates",
  T: "Two Players",
  B: "Bloody Mode",
};

// Codes of removed entries. Never give one to something else.
export const retired = [];

const entry = (code, name, description, adjustments, keywords, more) => ({
  code,
  name,
  description,
  adjustments,
  keywords,
  ...more,
});
const clip = { clip: true };
const invented = { note: "Made-up version" };

export const entries = [
  entry(
    "S01",
    "Score and Level",
    "The dark panel in the top left corner. The large number is the farthest row reached, with the level beside it.",
    [
      ["Emphasis", "The score is much larger than the level now; they could be equal."],
      ["Level detail", "Only the number now; it could also show the rows left to the next level."],
    ],
    "points counter rows distance header hud stage",
  ),
  entry(
    "S02",
    "Personal Best",
    "The panel with a crown next to the score. It shows the highest solo score saved on this device.",
    [
      ["Visibility", "Always on screen in solo play; it could hide until the score comes close."],
      ["Icon", "A crown over the number now; it could be a flag on the course at that row."],
    ],
    "record high score crown saved",
  ),
  entry(
    "S03",
    "New Best Highlight",
    "The best panel turns gold for a second when a run first beats the saved score.",
    [
      ["Duration", "One second now; it could stay gold until the run ends."],
      ["Repetition", "Only the first new best of a run lights it; every further row could."],
    ],
    "record beaten gold flash celebration",
  ),
  entry(
    "S04",
    "Pause Button",
    "The square button in the top right corner. It is the only control on screen during a normal run.",
    [
      ["Position", "Top right now; it could sit lower, within reach of the thumb."],
      ["Touch area", "The same as the visible square; it could reach past its edges."],
    ],
    "stop break menu two bars",
  ),
  entry(
    "S05",
    "Tap or Swipe Prompt",
    "The pill near the bottom before the first move. Its arrows move gently in and out, and the first hop removes it.",
    [
      ["Placement", "Below the fox now; it could sit right beside it."],
      ["Motion", "The arrows drift slowly; the whole pill could pulse instead."],
    ],
    "hint instruction start tutorial onboarding",
  ),
  entry(
    "S06",
    "Level Banner",
    "The gold label under the score panels. It appears for about a second on reaching a new level.",
    [
      ["Duration", "About a second; it could stay until the next hop."],
      ["Entrance", "It appears and disappears at once; it could slide or fade."],
    ],
    "level up announcement stage milestone",
  ),
  entry(
    "S07",
    "Resume Countdown",
    "The gold tile that counts 3, 2, 1 over a dimmed, frozen course after Resume. The line under the number runs down with it.",
    [
      ["Length", "Three seconds now; it could be one for a quick return."],
      ["Dimming", "The whole course is dark; the rows ahead could stay bright."],
    ],
    "3 2 1 timer get ready continue unpause",
  ),
  entry(
    "S08",
    "Shaded System Bars",
    "Dark strips over the course at the top and bottom edges, behind Android’s clock and navigation.",
    [
      ["Strength", "The course stays faintly visible; the strips could be clearer or solid."],
      ["Edge", "They end in a hard line; they could fade into the course."],
    ],
    "status bar navigation bar inset notch safe area tint",
    { note: "Android’s icons not shown" },
  ),

  entry(
    "W01",
    "Grass Bank",
    "A safe row of grass with small flowers and tufts. Every run starts on one, and each group of hazards ends at one.",
    [
      ["Texture", "Soft patches mark the tiles; clearer squares would make distances easier to judge."],
      ["Flowers", "Sparse now; more would make the meadow livelier but busier."],
    ],
    "median meadow lawn safe zone rest row ground",
  ),
  entry(
    "W02",
    "Verge",
    "The darker, wooded grass on both sides of the course. The fox can’t enter it, so its edge is the limit of play.",
    [
      ["Contrast", "Slightly darker than the course; a stronger difference would mark the edge better."],
      ["Density", "Thick with trees; fewer would show more of the traffic arriving."],
    ],
    "border side edge boundary forest out of bounds shoulder",
  ),
  entry(
    "W03",
    "Blocker",
    "A tree or rock standing on the playable strip. It fills one tile and stops a hop from any side.",
    [
      ["Frequency", "At most one on a bank now; more would force more sidesteps."],
      ["Recognition", "It looks like the scenery outside; it could have its own shape."],
    ],
    "obstacle boulder rock tree bush stone solid",
  ),
  entry(
    "W04",
    "Road",
    "A dark lane with pale edges and dashes. All its traffic moves one way at one speed.",
    [
      ["Direction cue", "Only the vehicles show it; arrows could be painted on the lane."],
      ["Lane marks", "Dashes run along the middle; they could be left out for a calmer picture."],
    ],
    "street lane asphalt highway traffic",
  ),
  entry(
    "W05",
    "Car",
    "The short vehicle, about one and a half tiles long. Some are taxis or have stripes, which changes nothing in play.",
    [
      ["Variety", "One body with several finishes; other shapes could join it."],
      ["Speed cue", "Fast and slow cars look the same; fast ones could look sportier."],
    ],
    "vehicle taxi automobile traffic hazard compact",
  ),
  entry(
    "W06",
    "Delivery Van",
    "The long vehicle with a parcel mark on its box. It covers almost twice the length of a car.",
    [
      ["Height", "Tall enough to hide a fox behind it; a lower box would show more."],
      ["Markings", "Every van carries the same parcel mark; there could be several companies."],
    ],
    "truck lorry vehicle parcel livery hazard",
  ),
  entry(
    "W07",
    "River",
    "One or two rows of water between the banks. Streaks on the surface show which way each row flows.",
    [
      ["Current", "Thin streaks now; bolder ones would show the direction sooner."],
      ["Depth", "Both rows share one color; faster water could be darker."],
    ],
    "water stream current wake shoreline",
  ),
  entry(
    "W08",
    "Log",
    "A floating trunk that carries the fox along with the current. Its length varies.",
    [
      ["Length", "Two to four tiles; shorter logs would be harder to land on."],
      ["Landing area", "Safe almost to the ends, without a mark; the bark could show the limit."],
    ],
    "timber raft trunk float platform",
  ),
  entry(
    "W09",
    "Stepping Stones",
    "Mossy stones fixed in the river. Each holds one tile and never moves.",
    [
      ["Spacing", "Every second column always has one; wider gaps would need more sidesteps."],
      ["Surface", "All of them have moss; slippery ones could look bare."],
    ],
    "rocks pads lily platform support",
  ),
  entry(
    "W10",
    "Railway",
    "Steel rails on wooden sleepers across the course. While the track is clear, it is as safe as grass.",
    [
      ["Presence", "Muted until a warning; it could always look dangerous."],
      ["Sleepers", "Closely spaced; fewer would look calmer while the course scrolls."],
    ],
    "train track rails sleepers ties line",
  ),
  entry(
    "W11",
    "Clear Signal",
    "The striped post beside a track with a green light. It stands on the side the next train comes from.",
    [
      ["Size", "About as tall as the fox; a taller one would show above traffic."],
      ["Side", "Only where the train arrives; there could be one at each end."],
    ],
    "railway light lamp post green safe crossing",
  ),
  entry(
    "W12",
    "Train Warning",
    "The signal flashes red, the rails glow and an arrow shows which way the train will go. It starts a second and a half before the train.",
    [
      ["Lead time", "The same at every level; it could shorten as levels rise."],
      ["Glow", "The whole track lights up; the glow could run along it with the train."],
    ],
    "red light flashing alarm bell danger signal arrow",
  ),
  entry(
    "W13",
    "Distant Track Sign",
    "A red light and arrow lying along a track whose signal post is off screen or behind the panels.",
    [
      ["Position", "Between the score panels and the pause button; it could follow the train’s side."],
      ["Reach", "Shown for every warned track in view; it could be limited to the nearest."],
    ],
    "far railway warning arrow badge horizon signal",
  ),
  entry(
    "W14",
    "Train Passing",
    "The train crosses the whole screen in under two seconds. The signal stays red until its tail has cleared.",
    [
      ["Length", "Three cars now; more would keep the track closed for longer."],
      ["Aftermath", "The track turns quiet at once; dust or shaking could follow."],
    ],
    "tram express locomotive carriage railway",
    clip,
  ),
  entry(
    "W15",
    "Drift Arrow",
    "A small dark sign above the fox when a log has carried it close to the edge. It points to the side where the ride ends.",
    [
      ["Timing", "It appears within one tile of the edge; it could come earlier."],
      ["Urgency", "It looks the same until the end; it could flash as the edge gets close."],
    ],
    "edge warning river log carried away sweep off",
  ),

  entry(
    "C01",
    "Fox Courier",
    "The character of the solo game: a fox with a teal scarf and a delivery pack. It faces the way it last moved.",
    [
      ["Size", "Smaller than a tile; a larger fox would be easier to spot but harder to judge."],
      ["Idle", "It stands still while waiting; it could look around or flick its tail."],
    ],
    "player character avatar hero animal backpack",
  ),
  entry(
    "C02",
    "Hop and Turn",
    "A short, low arc from one tile to the next. The head turns first, and the pack and tail follow.",
    [
      ["Height", "Half a tile now; a higher arc would look livelier but float more."],
      ["Landing", "The fox squashes a little; a stronger squash would add weight."],
    ],
    "jump move step leap animation walk",
    clip,
  ),
  entry(
    "C03",
    "Blocked Move",
    "The quick shake when a hop is refused by a blocker or the edge of the course. The fox stays where it is.",
    [
      ["Strength", "A slight shake; it could lean toward the obstacle and bounce back."],
      ["Obstacle", "Nothing else reacts; the tree or rock could shake too."],
    ],
    "bump denied wall can't refuse wobble",
    clip,
  ),
  entry(
    "C04",
    "Stumble",
    "Hopping into the side of a passing vehicle throws the fox back to its last tile. Three gold marks show the knock.",
    [
      ["Marks", "Three short rays; stars or a puff of dust could replace them."],
      ["Recovery", "As quick as a normal hop; a longer daze would punish the mistake."],
    ],
    "bounce side hit knock back recoil car door",
    clip,
  ),
  entry(
    "C05",
    "Landing Dip",
    "A log sinks a little under the fox, rises and settles. Stones do the same, but less and faster.",
    [
      ["Depth", "A small dip; a deeper one would make logs feel heavier."],
      ["Water", "The surface around it stays calm; a ring could spread from the log."],
    ],
    "log bob bounce sink float water landing",
    clip,
  ),
  entry(
    "C06",
    "Camera Follow",
    "The view glides forward after each safe landing and keeps the fox in the lower third of the screen.",
    [
      ["Speed", "A third of a second per row; a slower glide would feel softer."],
      ["Look-ahead", "At least seven rows ahead; showing more would make everything smaller."],
    ],
    "scroll view pan movement screen",
    clip,
  ),
  entry(
    "C07",
    "Splash",
    "Rings and drops where the fox missed a log or stone. The result card follows half a second later.",
    [
      ["Size", "The drops rise higher than the fox; a smaller splash would be gentler."],
      ["Length", "Half a second; it could last longer before the card appears."],
    ],
    "water drown fall miss loss death river",
    clip,
  ),
  entry(
    "C08",
    "Traffic Hit",
    "The fox is squashed flat and colored scraps fly up when a bumper reaches it. The traffic keeps moving.",
    [
      ["Scraps", "Cream, gold and red pieces; parcels could fly out instead."],
      ["Traffic", "It drives on; the vehicle that hit the fox could brake."],
    ],
    "crash squash run over car loss death impact",
    clip,
  ),

  entry(
    "M01",
    "Pause Menu",
    "The cream card over the dimmed course while a run is paused. The heading is on top, with Resume first below it.",
    [
      ["Order", "Resume is at the top; it could be at the bottom, closer to the thumb."],
      ["Dimming", "The course stays visible behind; it could be darker to rest the eyes."],
    ],
    "paused card dialog modal popup options settings",
  ),
  entry(
    "M02",
    "Card Heading",
    "The dark bar with rounded corners and two gold studs on top of every card. It names the card.",
    [
      ["Height", "As tall as a button; a slimmer bar would leave room for more below."],
      ["Studs", "Decoration only; they could be removed or become icons."],
    ],
    "title bar header rivets dots card top",
  ),
  entry(
    "M03",
    "Sound Switch",
    "The mint button in the pause menu, shown here with sound off. Its label and speaker icon change together.",
    [
      ["State", "Both states are mint; “off” could look muted."],
      ["Scope", "One switch for all sound; effects and warnings could be separate."],
    ],
    "mute audio volume speaker toggle off on",
  ),
  entry(
    "M04",
    "Restart and Exit",
    "Two half-width buttons that share a row in the pause menu. Exit goes to the home screen and keeps the run paused.",
    [
      ["Risk", "Both look alike; Restart could stand out, as it ends the run."],
      ["Icons", "Text only, unlike the full buttons; both could get one."],
    ],
    "quit leave close home half button pair",
  ),
  entry(
    "M05",
    "Restart Question",
    "The card that asks before a live run is abandoned. Cancel leads back to the pause menu.",
    [
      ["When", "It asks in every live run; it could skip runs that have barely begun."],
      ["Default", "Restart is gold like Resume; Cancel could be the prominent one."],
    ],
    "confirm are you sure abandon dialog",
  ),
  entry(
    "M06",
    "Result Card",
    "The card after a loss. Its heading names what happened, with the score, the best and Retry below.",
    [
      ["Delay", "Half a second after the loss; it could wait until the effect has settled."],
      ["Content", "Score and best only; it could add the level or the distance to the best."],
    ],
    "game over death end lost score retry",
  ),
  entry(
    "M07",
    "New Best Badge",
    "The dark badge under the scores on the result card. It appears only when the run beat the saved best.",
    [
      ["Emphasis", "Small and below the scores; it could replace the heading."],
      ["Detail", "It only says so; it could show by how many rows."],
    ],
    "record high score label celebration",
  ),

  entry(
    "U01",
    "Update Check",
    "The last button in the pause menu, with the installed version under its label. The game looks for a new version only when it is tapped.",
    [
      ["Prominence", "A full button; it could be a small line of text at the bottom."],
      ["Version", "It shows here only; it could move to the heading."],
    ],
    "check for updates version about upgrade",
  ),
  entry(
    "U02",
    "Check Answer",
    "The same button after a check found nothing newer. While checking, or after a failed check, only its text changes.",
    [
      ["Feedback", "Text only; a tick or a spinner could replace the arrow."],
      ["Lifetime", "It lasts until the menu closes; it could stay for the day."],
    ],
    "up to date latest checking failed no update status",
  ),
  entry(
    "U03",
    "Update Offer",
    "The button turns mint when a newer version was found, and names both versions. It opens the release notes.",
    [
      ["Placement", "Still the last button; it could move to the top of the menu."],
      ["Text", "Two version numbers; it could say what is new instead."],
    ],
    "new version available upgrade found",
    invented,
  ),
  entry(
    "U04",
    "Update Button",
    "A mint button under Pause on the starting bank. It appears only after a check found a new version, and never during a run.",
    [
      ["Size", "Wider than the pause button; an icon alone would cover less of the course."],
      ["Persistence", "It returns on every start until the update is installed; it could be dismissed."],
    ],
    "new version start screen download badge",
  ),
  entry(
    "U05",
    "Release Notes",
    "The card with the new version, the installed one and what changed. In a run, it says that updating ends it.",
    [
      ["Length", "The card grows with the notes and then cuts them off; they could scroll."],
      ["Warning", "The line about the run is plain text; it could stand out."],
    ],
    "changelog update card what's new not now",
    invented,
  ),
  entry(
    "U06",
    "Download Progress",
    "A gold bar with the megabytes above it while an update downloads. Cancel is the only button.",
    [
      ["Measure", "Megabytes now; a percentage or the time left could replace them."],
      ["Blocking", "The card has to stay open; the download could go on in the background."],
    ],
    "loading bar percent downloading update megabytes",
    invented,
  ),
  entry(
    "U07",
    "Permission Request",
    "The card that explains why Android will ask for permission, before it does. It appears only on the first update.",
    [
      ["Guidance", "Words only; a small picture of Android’s switch could help."],
      ["Moment", "After tapping Update; it could be part of the release notes."],
    ],
    "allow from this source settings install unknown apps",
  ),
  entry(
    "U08",
    "Update Failure",
    "The card that names why an update did not install and offers another try.",
    [
      ["Detail", "One short reason; it could link to the download page."],
      ["Retry", "Always by hand; a lost connection could retry by itself."],
    ],
    "error failed not updated connection storage try again",
  ),

  entry(
    "T01",
    "2 Players Button",
    "The gold button between the best and Pause before the first hop. It appears only on a large, nearly square screen.",
    [
      ["Visibility", "Hidden on phones; it could be shown there with a reason."],
      ["Position", "In the top row; it could sit beside the prompt at the bottom."],
    ],
    "multiplayer together versus foldable tablet unfolded",
  ),
  entry(
    "T02",
    "Mode Choice",
    "The card with Co-op, Race and Solo. The first two have a line below their name that explains scoring.",
    [
      ["Explanation", "One line each; a small picture of the split or shared screen could help."],
      ["Memory", "It asks every time; it could remember the last mode."],
    ],
    "two players menu co-op race select versus",
  ),
  entry(
    "T03",
    "Co-op Rules Line",
    "The dark line above the ready buttons that sums up co-op in one sentence.",
    [
      ["Presence", "Shown before every game; it could disappear after a few."],
      ["Controls", "It explains scoring only; it could also say which half moves whom."],
    ],
    "instruction hint lobby shared life explanation",
  ),
  entry(
    "T04",
    "Ready Buttons",
    "One button for each half of the screen, for the fox and the rabbit. A button turns dark once its player is ready, as the fox’s is here.",
    [
      ["Touch area", "The whole half counts as the button; that could be made visible."],
      ["Undo", "Ready is final; a second tap could take it back."],
    ],
    "lobby join tap when ready player start co-op",
  ),
  entry(
    "T05",
    "Race Ready Panel",
    "The panel on each board before a race, with the rule above a button in the player’s color.",
    [
      ["Difference", "Only the text changes when ready; the button could change color, as in co-op."],
      ["Position", "Low on the board; it could be centered over the course."],
    ],
    "lobby join tap when ready one life versus",
  ),
  entry(
    "T06",
    "Solo Button",
    "A small button where Pause normally is, before a two-player game begins. It leads back to the solo game.",
    [
      ["Label", "One word; a back arrow would say more clearly what it does."],
      ["Reach", "In the corner, where a stray tap is unlikely; it could join the ready buttons."],
    ],
    "back leave exit lobby single player",
  ),
  entry(
    "T07",
    "Co-op Badge",
    "The mint panel at the left of the shared score. It names the mode, and turns gold with “Level up” at a new level.",
    [
      ["Use", "Mostly idle; it could show how far apart the two are."],
      ["Level up", "It replaces the solo game’s banner; it could show that as well."],
    ],
    "mode label team header shared score",
  ),
  entry(
    "T08",
    "Wait Notice",
    "The co-op badge changes to name the partner who is too far behind. The leader’s hop is refused for as long.",
    [
      ["Place", "In the badge at the top; it could float above the leader."],
      ["Warning", "It appears only after a refused hop; it could warn one row earlier."],
    ],
    "wait for rabbit fox distance leader too far apart",
  ),
  entry(
    "T09",
    "Co-op Countdown",
    "The gold “Ready” panel at the top right that counts down while the shared course stays visible.",
    [
      ["Size", "Small, to keep the crossing in view; a large tile would be harder to miss."],
      ["Sides", "One panel for both; each half could have its own."],
    ],
    "3 2 1 timer start get ready shared",
  ),
  entry(
    "T10",
    "Rabbit Courier",
    "The second player in co-op: a white rabbit with a gold scarf and pack. Its ears trail behind each hop.",
    [
      ["Ears", "They bend a little; more swing would make hops livelier."],
      ["Distinction", "Its color and ears tell it from the fox; a mark above it could help in a crowd."],
    ],
    "bunny partner player two character animal",
  ),
  entry(
    "T11",
    "Hidden Player Outline",
    "A faint shape of the fox or rabbit seen through a vehicle that passes in front of it. It appears only in co-op.",
    [
      ["Strength", "Faint now; a bright outline would be easier to find."],
      ["Scope", "Co-op only; solo and race could show it too."],
    ],
    "silhouette ghost behind van see through occluded x-ray",
  ),
  entry(
    "T12",
    "Player Badge",
    "The label at the top left of each board in a race. Player 1 is mint and Player 2 is gold, on every panel of their side.",
    [
      ["Character", "Both race as foxes; the badge could show a face."],
      ["Standing", "It only names the player; it could show who leads."],
    ],
    "name tag player 1 player 2 color race header",
  ),
  entry(
    "T13",
    "Board Divider",
    "The thin dark line between the two boards of a race. Touches count for the side where they begin.",
    [
      ["Width", "A thin line; a wider band would keep thumbs further apart."],
      ["Meaning", "Decoration now; it could show both players’ progress."],
    ],
    "split screen middle line separator fold hinge",
  ),
  entry(
    "T14",
    "Out Notice",
    "The dark panel over a dimmed board once its player has lost. It keeps the score they reached.",
    [
      ["Detail", "Only the score; it could name the cause, as the solo card does."],
      ["Dimming", "The board goes dark; it could stay bright to follow the traffic."],
    ],
    "eliminated dead lost race out at score",
  ),
  entry(
    "T15",
    "Score to Beat",
    "The line at the bottom of the remaining player’s board. It says which row wins the race.",
    [
      ["Form", "A row number; a finish line drawn on that row would show it directly."],
      ["Audience", "Only the player behind sees it; the leader could see their margin."],
    ],
    "reach to win target catch up trailing goal",
  ),
  entry(
    "T16",
    "Race Result",
    "Both boards show a card at the end, one for each player’s outcome. Colored tiles compare the two scores.",
    [
      ["Winner", "Both cards look alike apart from the heading; the winner’s could be gold."],
      ["Series", "Each race stands alone; the tiles could count wins across rematches."],
    ],
    "you win you lose draw rematch standings verdict",
  ),
  entry(
    "T17",
    "Co-op Result",
    "The card after a shared run ends, with the team score, Try Again and Solo.",
    [
      ["Blame", "It doesn’t say who was hit; it could show the character."],
      ["Record", "No best is kept for teams; it could show one."],
    ],
    "run over game over team score try again",
  ),
  entry(
    "T18",
    "Unfold Notice",
    "The card on the cover screen when the device is folded during a two-player game. The score is kept.",
    [
      ["Wording", "Two short lines; a picture of the unfolding phone could replace them."],
      ["Expiry", "It waits forever; it could return to solo after a while."],
    ],
    "folded cover screen continue foldable small screen",
  ),
  entry(
    "T19",
    "Leave Question",
    "The card that asks before a two-player game is given up. In a race, both boards show it.",
    [
      ["Agreement", "Either player can decide; it could need both."],
      ["Copies", "One on each board; a single card in the middle would be clearer."],
    ],
    "confirm exit to solo quit race co-op abandon",
  ),

  entry(
    "B01",
    "Bloody Heading",
    "The pause heading after five quick taps on it: red, dripping, with a skull at each end. Five more taps turn the mode off.",
    [
      ["Discovery", "No hint anywhere; the heading could react to the first taps."],
      ["Drips", "They hang still; they could run when the mode turns on."],
    ],
    "gore mode secret easter egg skull blood title",
  ),
  entry(
    "B02",
    "Red Pause Button",
    "The pause button is red for as long as bloody mode is on. It is the only permanent sign of the mode.",
    [["Signal", "Only the button changes; the score panel could turn red as well."]],
    "indicator gore mode on active",
  ),
  entry(
    "B03",
    "Nine Lives Switch",
    "A switch under the score on the starting bank, only in bloody mode. The lamp is lit and the panel red while Nine Lives is on.",
    [
      ["Goal line", "The small text names the row to reach; it could show the fewest foxes so far."],
      ["Shape", "A button with a lamp; a sliding switch would look more like a setting."],
    ],
    "toggle mode lamp challenge row 45",
  ),
  entry(
    "B04",
    "Foxes Left",
    "The red panel that takes the place of the best during Nine Lives. It counts the fox in play.",
    [
      ["Form", "A number; nine small heads could be crossed out instead."],
      ["Alarm", "It looks the same down to the last fox; that one could flash."],
    ],
    "lives remaining counter nine lives",
  ),
  entry(
    "B05",
    "Fallen Fox",
    "In Nine Lives, a lost fox stays on the road and the vehicles behind it stop. In a river, it floats and can be stood on.",
    [
      ["Queue", "Vehicles leave room to pass between them; closer ones would block the way."],
      ["Lifetime", "Bodies stay for the whole run; they could fade after a few foxes."],
    ],
    "body corpse traffic jam queue dead nine lives stepping",
  ),
  entry(
    "B06",
    "Delivery Card",
    "The card for completing Nine Lives. A row of dots shows the foxes: red for lost, green for the one that made it, pale for unused.",
    [
      ["Dots", "Same size for all; each could show how its fox was lost."],
      ["Record", "The fewest foxes stand below as text; a new record could be marked."],
    ],
    "delivered finish win goal nine lives lamps",
  ),
  entry(
    "B07",
    "Chalk Outline",
    "A white outline on a road or track where an earlier solo run ended, over a dried stain.",
    [
      ["Age", "All look equally fresh; older ones could fade."],
      ["Pose", "One shape, sometimes mirrored; it could follow how the fox was hit."],
    ],
    "crime scene marker memorial death spot stain",
  ),
  entry(
    "B08",
    "Roadside Cross",
    "A small cross on the bank before the hazard that ended an earlier run. It stands between tiles and never blocks a hop.",
    [
      ["Detail", "All are plain; one could carry the score it marks."],
      ["Number", "Up to two on one spot; more could gather at a deadly crossing."],
    ],
    "grave memorial tombstone death marker",
  ),
  entry(
    "B09",
    "River Wreath",
    "A floating ring of leaves and flowers where a river ended an earlier run.",
    [
      ["Motion", "It bobs in place; it could drift with the current."],
      ["Size", "Smaller than a stone; a larger one could be mistaken for a support."],
    ],
    "memorial flowers grave water drowned",
  ),
  entry(
    "B10",
    "Fins",
    "Dark fins that circle in every river once a solo run has drowned, up to five. They gather when the fox comes near.",
    [
      ["Number", "One for each drowning; they could depend on the level instead."],
      ["Threat", "They change nothing in play; a bump against the log could unsettle the player."],
    ],
    "shark fish river predator swim",
  ),
  entry(
    "B11",
    "The Eye",
    "A large shape with one yellow eye that keeps pace behind the fox in a river. It appears after eight drownings.",
    [
      ["Distance", "About two tiles behind; it could creep closer the longer the fox waits."],
      ["Blink", "Every few seconds; it could stare without blinking."],
    ],
    "monster leviathan creature river one eye lurking",
  ),
  entry(
    "B12",
    "Bandages",
    "Each knock against a moving vehicle costs a part: first an ear, then the tail, then the pack. Gauze covers what is missing.",
    [
      ["Order", "Always the same; it could depend on the side that was hit."],
      ["Effect", "Appearance only; a missing part could slow the fox."],
    ],
    "wound injury ear tail pack missing hurt gauze",
  ),
  entry(
    "B13",
    "Bloody Paw Prints",
    "Red prints that a wounded fox leaves where it lands on grass, roads and tracks. They point the way it went.",
    [
      ["Length", "A long trail remains; only the last few prints could stay."],
      ["Fading", "All are equally red; older ones could dry."],
    ],
    "footprints trail tracks wounded steps",
  ),
  entry(
    "B14",
    "Bloody Hit",
    "In bloody mode, a bumper scatters the fox and its pack along the road. It lasts longer than the normal effect.",
    [
      ["Amount", "Pieces, spray and a long smear; fewer pieces would read more clearly."],
      ["Speed", "Real time; a moment of slow motion could stress the impact."],
    ],
    "gore blood splatter crash bones death impact",
    clip,
  ),
  entry(
    "B15",
    "Coroner’s Report",
    "The result card of bloody mode. Five dry findings stand above Killcam, Drive It and Retry.",
    [
      ["Findings", "Five short lines; they could be typed out one by one."],
      ["Drive It", "Offered only after something with wheels; it could stay visible but disabled."],
    ],
    "result game over cause of death autopsy recovered parcel",
  ),
  entry(
    "B16",
    "Killcam",
    "A close, half-speed replay of the last seconds between two black bars. A tap skips it.",
    [
      ["Zoom", "Almost twice as close; it could start wide and move in."],
      ["Bars", "They hold the labels; a full picture with small labels would show more."],
    ],
    "replay slow motion letterbox recording camera",
  ),
  entry(
    "B17",
    "Driving Counters",
    "The foxes hit, the best so far and the seconds left, in place of the score while driving. The seconds turn gold near the end.",
    [
      ["Order", "Hits first, then time; time could be the larger one."],
      ["Ending", "Gold for the last five seconds; a ticking sound could join it."],
    ],
    "foxes hit timer seconds drive it shift hunt",
  ),
  entry(
    "B18",
    "Pedal Hint",
    "The line that explains the one control while driving, with a bar for the speed. It disappears for good after the first proper use.",
    [
      ["Speed bar", "It goes with the hint; it could stay as a speedometer."],
      ["Return", "It never comes back; it could return after a long pause."],
    ],
    "hold to drive brake accelerate instruction speed gas",
  ),
  entry(
    "B19",
    "Shift Card",
    "The card after thirty seconds at the wheel, with the foxes hit, the best and another shift.",
    [
      ["Detail", "Only the total; it could add the top speed or the longest streak."],
      ["Way back", "Back to Crossing starts a new run; it could return to the report."],
    ],
    "shift over drive again result hunt score",
  ),
  entry(
    "B20",
    "Rescue Notice",
    "The co-op badge turns red when a partner is down in bloody mode. It names who to fetch, and then says to drag them to grass.",
    [
      ["Place", "At the top left; an arrow above the fallen partner would be closer to the action."],
      ["Urgency", "No time limit; a countdown would add pressure."],
    ],
    "go and get drag to grass revive partner down",
  ),
  entry(
    "B21",
    "Dragged Partner",
    "The body trails behind the player who picked it up. Hops take twice as long until they reach grass.",
    [
      ["Speed", "Half as fast; it could depend on who drags whom."],
      ["Trail", "The road stays clean behind them; it could show a smear."],
    ],
    "haul carry rescue body revive tow co-op",
  ),
];
