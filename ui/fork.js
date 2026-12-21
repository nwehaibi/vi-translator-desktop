// fork: the Xbox fork's additions to the app's window (see FORK.md), kept out of app.js and the app's
// dictionaries so the original app's updates merge without conflicts:
// - its own words in Arabic (looked up before the app's: the app's dictionaries stay as they are);
// - Show on → "Measurement (this copy)": the measurement log's switch (fork-settings.json; off by
//   default), a section of its own after the app's Debugging. Not inside it: the original shows
//   Debugging in development builds only (app.js: dev_build), and this copy's builds are release ones;
// - the update banner: updates of the original app are only announced in this copy (installing one
//   would replace this build and its Xbox support), with a link to the new version's page;
// - Source → "Game picture 1920 × 1080 (this copy)", under "Part of the window", for the Xbox window (the
//   app's own window with Microsoft's player): its switch, the stream's own size and the picture the
//   reading gets after the cut, told apart, and what was checked (src-tauri's fork_picture.rs);
// - Game pages → "Game pages on Xbox (this copy)", above the game's own switches: the switch of this copy's
//   Xbox layer over the game's pages script (core's fork/xbox_pages.rs), and whether the source is an Xbox; with
//   this copy's dialogue switches under it (the reading hold's next to the quick clear's: core's fork/reading_hold.rs);
// - "Measurement (this copy)" again: the evidence recorder for field tests (src-tauri's fork_evidence.rs), the dialogue
//   sampler (src-tauri's fork_sampler.rs: its switch, its storage limit, its folder and what it has saved) and the
//   original's own frame saver (Debugging's "Save frames to disk", driven through its own controls).
(() => {
  const WORDS = {
    ar: {
      "Measurement (this copy)": "القياس (هذه النسخة)",
      "This copy's (Xbox) tools to measure how the app reads, translates and shows each line, and what that costs the PC. They change nothing the app reads or shows.":
        "أدوات هذه النسخة (Xbox) لقياس قراءة التطبيق لكل سطر وترجمته وعرضه، وما يكلّفه ذلك الجهاز. لا تغيّر شيئًا مما يقرؤه التطبيق أو يعرضه.",
      "The measurement tools could not be loaded: {e}": "تعذّر تحميل أدوات القياس: {e}",
      "Measurement log (a file per session)": "سجل القياس (ملف لكل جلسة)",
      "Records what happens to each line read — first seen, sent to the translator, translated (and from where), shown, hidden, sent to and drawn on a TV — and why a line was lost. For measurements only: it changes nothing the app reads or shows. Off by default.":
        "يسجّل ما يجري لكل سطر مقروء — أول ظهور، والإرسال إلى المترجم، والترجمة (ومصدرها)، والعرض، والإخفاء، والإرسال إلى التلفاز ورسمه عليه — وسبب فقد أي سطر. للقياس فقط: لا يغيّر شيئًا مما يقرؤه التطبيق أو يعرضه. مطفأ افتراضيًا.",
      "Size of a log part (MB; a session goes on in a new part when one is full: nothing is deleted)": "حجم جزء السجل (ميغابايت؛ تكمل الجلسة في جزء جديد عند امتلائه: لا يُحذف شيء)",
      "Open the log's folder": "افتح مجلد السجل",
      "The fork's settings could not be saved: {e}": "تعذّر حفظ إعدادات النسخة: {e}",
      "Version {version} of the original app is out. This copy (Xbox) doesn't install it: its changes come merged into this copy's own builds.":
        "صدر الإصدار {version} من التطبيق الأصلي. هذه النسخة (Xbox) لا تثبّته: تصل تغييراته مدمجة في إصدارات هذه النسخة.",
      "Release page": "صفحة الإصدار",
      "Game pages on Xbox (this copy)": "صفحات اللعبة على Xbox (هذه النسخة)",
      "Translate the game's pages on Xbox": "ترجمة صفحات اللعبة على Xbox",
      "The game's pages below, as the developer translates them, on an Xbox picture: its Back button Ⓑ, its picture's levels (dimmer whites, lighter dark bars, paler pink) and Xbox's buttons, never PlayStation's. Only while the source is an Xbox (the Xbox window or the app's own Xbox player). Off: the pages script as the original app has it.":
        "صفحات اللعبة أدناه كما يترجمها المطوّر، على صورة Xbox: زر الرجوع Ⓑ، ومستويات صورته (أبيض أخفت، وأشرطة داكنة أفتح، ووردي أبهت)، وأزرار Xbox لا PlayStation. تعمل ما دام المصدر Xbox (نافذة Xbox أو مشغّل Xbox في التطبيق). مطفأ: سكربت الصفحات كما في التطبيق الأصلي.",
      "The source now is an Xbox: the layer is on with the switch.": "المصدر الآن Xbox: تعمل الطبقة ما دام المفتاح مفعّلًا.",
      "The source now isn't an Xbox: the pages as the original app reads them (the layer waits for an Xbox source).": "المصدر الآن ليس Xbox: تُقرأ الصفحات كما في التطبيق الأصلي (تنتظر الطبقة مصدر Xbox).",
      "The interaction prompts at the bottom right (GREET Ⓐ, TAUNT Ⓧ…)": "خيارات التفاعل أسفل اليمين (GREET Ⓐ وTAUNT Ⓧ…)",
      "Each prompt's Arabic just left of it, with its own button, while the subtitles are read as usual. On an Xbox only, with the game pages on Xbox.":
        "عربية كل خيار يسار الخيار مباشرة مع زره، والحوارات تُقرأ كالمعتاد. على Xbox فقط، مع تفعيل صفحات اللعبة على Xbox.",
      "A vehicle's card (access, security, tracker…)": "بطاقة المركبة (الوصول، والأمان، والتتبع…)",
      "The dialogue's Arabic gone with its English (Clear after itself)": "إخفاء ترجمة الحوار مع اختفاء الإنجليزية (Clear after نفسه)",
      "The dialogue's Arabic kept up for its reading time": "مهلة قراءة الحوار: تبقى الترجمة حتى تُقرأ",
      "On an Xbox: when a subtitle's English goes and no line takes its place, its Arabic stays until it has been up long enough to read (15 characters a second, 1 s at the least), at most 1.5 s after the English went. The next line still goes up the moment it's ready, and a page still clears it at once. Off: it goes with its English, exactly as in the version before (9a05cff).":
        "على Xbox: حين تختفي إنجليزية سطر الحوار ولا يحل محله سطر آخر، تبقى ترجمته حتى يمضي وقت يكفي لقراءتها (15 حرفًا في الثانية، وثانية واحدة على الأقل)، وبحد أقصى 1.5 ثانية بعد اختفاء الإنجليزية. السطر التالي يظهر فور جاهزيته كما كان، وأي صفحة تمسحها فورًا. أطفئه لتختفي الترجمة مع الإنجليزية تمامًا كما في الإصدار السابق (9a05cff).",
      "Read the dialogue first on each frame (before the pages and the phone)": "قراءة الحوار أولًا في كل إطار (قبل فحص الصفحات والجوال)",
      "Off by default. On an Xbox: a new subtitle is read before the game's pages, the phone and the help box are looked for on the same frame, so its Arabic comes sooner; never while a page is up. Where the subtitles' area holds other text (a vehicle's card, a menu), the phone, the help box and the pause menu come later: leave it off unless trying it.":
        "مطفأ افتراضيًا. على Xbox: يُقرأ سطر الحوار الجديد قبل فحص صفحات اللعبة والجوال وصندوق المساعدة في الإطار نفسه، فتصل عربيته أسرع، ولا يحدث ذلك ما دامت صفحة ظاهرة. لكن حين يكون في منطقة الحوار نص آخر، كبطاقة مركبة أو قائمة، تتأخر ترجمة الجوال وصندوق المساعدة وقائمة الإيقاف. أبقه مطفأً إلا للتجربة.",
      "Leave misread dialogue lines out": "تجاهل قراءات الحوار المشوهة",
      "A line of a dialogue block gone: its Arabic goes with it": "ذهاب سطر من كتلة الحوار: تذهب عربيته معه",
      "On an Xbox: when a line of stacked subtitle lines leaves (the top one, as a rule), the lines left are a new block, their translation up at once. The developer's rules took them for the block still up, its top speaker's name faded out or a word of it not read, and the whole block's Arabic stayed (12-18's session: 3.9 s after the line had gone). Turn it off for the developer's rules.":
        "على Xbox: حين يذهب سطر من أسطر الحوار المتراكمة (الأعلى عادةً)، تصبح الأسطر الباقية كتلة جديدة تُعرض ترجمتها فورًا. قاعدتا المطوّر كانتا تعدّانها الكتلة نفسها، وقد بهت اسم المتحدث الأعلى أو فاتت القارئَ كلمة منها، فتبقى ترجمة الكتلة كاملة (جلسة 12-18: 3.9 ثوانٍ بعد ذهاب السطر). أطفئه للعودة إلى قاعدتي المطوّر.",
      "On an Xbox: a subtitle the reader misread on a frame it couldn't read well (\"staff Men be Hey no\" for \"Staff Member: Hey, no\": its name, marks and first word lost, the reader not sure of it, the memory not knowing it) isn't translated; the line is read again on the next frames. A line whose first word is whole, or with any mark, is never left out. Turn it off to have every reading translated, as the developer's.":
        "على Xbox: لا يُترجم سطر حوار أخطأ القارئ قراءته في إطار غير واضح، مثل «staff Men be Hey no» بدل «Staff Member: Hey, no». المقصود قراءة فقدت اسم المتحدث وعلامات الترقيم وأول كلمة سليمة، ولم يجزم بها القارئ، ولا تعرفها الذاكرة. يُقرأ السطر من جديد في الإطارات التالية. لا يُستبعد أبدًا سطر أول كلمة فيه سليمة، ولا سطر فيه أي علامة. أطفئه لتُترجم كل قراءة كما في نسخة المطوّر.",
      "On an Xbox: a subtitle's Arabic goes once its English has been missing for Clear after, as set in Timing, not after the developer's floor of 250 ms, which kept it up about three reading passes after its English had gone. Turn it off if a subtitle's Arabic goes off and comes back while its English is still up: the developer's floor again.":
        "على Xbox: تختفي عربية سطر الحوار حين تغيب إنجليزيته مدة Clear after المضبوطة في التوقيت، لا بعد الحد الأدنى للمطوّر 250 مللي ثانية الذي كان يبقيها نحو ثلاث دورات قراءة بعد اختفاء الإنجليزية. أطفئه إن رأيت عربية سطر تختفي ثم تعود والإنجليزية ما زالت ظاهرة: يعود حد المطوّر.",
      "The card shown over BACK when a vehicle is looked at: drawn again just left of the game's, its titles and values translated, the vehicle's name and its icons as the game has them.":
        "البطاقة التي تظهر فوق BACK عند معاينة مركبة: تُرسم مرة أخرى يسار بطاقة اللعبة مباشرة، بعناوينها وقيمها مترجمة، واسم المركبة وأيقوناتها كما في اللعبة.",
      "Turn this copy's newest Xbox fixes off (to compare)": "تعطيل أحدث إصلاحات Xbox في هذه النسخة (للمقارنة)",
      "For a test only: the page's title, tabs and buttons kept while their picture is the same; a white button in a help line found at the stream's levels; a tab read wrong named by the ones beside it; the map's buttons with Xbox's own icons. Off (the usual): the fixes on.":
        "للاختبار فقط: إبقاء عنوان الصفحة وتبويباتها وأزرارها ما دامت صورتها لم تتغير، واكتشاف زر أبيض في سطر المساعدة بمستويات البث، وتسمية التبويب المقروء خطأً بجيرانه، وأيقونات Xbox النظيفة لأزرار الخريطة. مطفأ (المعتاد): الإصلاحات مفعّلة.",
      "Game picture 1920 × 1080 (this copy)": "صورة اللعبة 1920 × 1080 (هذه النسخة)",
      "Keeps the Xbox window's inner area at 1920 × 1080 (the stream's own size, nothing scaled by this app), cuts the frame read to it without the title bar and the window's frame, and does so again by itself — each time the window opens, or its size changes. Off: the app's own way (the part of the window chosen above).":
        "يُبقي منطقة محتوى نافذة Xbox على 1920 × 1080 (حجم البث نفسه، دون أي تكبير من هذه النسخة)، ويقص الإطار المقروء عليها دون شريط العنوان وحواف النافذة، ويعيد ذلك تلقائيًا عند كل فتح للنافذة أو تغيّر لحجمها. مطفأ: يعمل التطبيق بطريقته الأصلية («جزء من النافذة» المختار أعلاه).",
      "Set to 1920 × 1080": "اضبط على 1920 × 1080",
      "Stop": "أوقف الضبط",
      "Check now": "تحقّق الآن",
      "on": "مفعّل",
      "off": "مطفأ",
      "Setting the window and checking ... (keep the game moving)": "جارٍ ضبط النافذة والتحقق ... (أبقِ اللعبة تتحرك)",
      "Checking ... (keep the game moving)": "جارٍ التحقق ... (أبقِ اللعبة تتحرك)",
      "The stream's own resolution": "دقة البث الأصلية",
      "unknown": "غير معروفة",
      "drawn one for one": "تُعرض بكسلًا لكل بكسل",
      "drawn ×{k} by Microsoft's player": "يكبّرها مشغّل Microsoft ×{k}",
      "drawn at {k} of its size by Microsoft's player": "يصغّرها مشغّل Microsoft إلى {k} من حجمها",
      "The picture the reading gets, after the cut": "الصورة الواصلة إلى القراءة بعد القص",
      "none yet": "لا صورة بعد",
      "Xbox window: inner area {w} × {h} · frame captured {rw} × {rh} · cut {cw} × {ch} from ({x}, {y})": "نافذة Xbox: منطقة المحتوى {w} × {h} · الإطار الملتقط {rw} × {rh} · القص {cw} × {ch} من ({x}، {y})",
      "Xbox window: inner area {w} × {h}": "نافذة Xbox: منطقة المحتوى {w} × {h}",
      "Changes since the app started: the window's size {r} · the cut {c}": "التغييرات منذ تشغيل التطبيق: حجم النافذة {r} · القص {c}",
      "(the page asked {s} s ago)": "(سُئلت الصفحة قبل {s} ث)",
      "(the moving picture checked {s} s ago)": "(فُحصت الصورة المتحركة قبل {s} ث)",
      "✓ All checked: the picture the reading gets is 1920 × 1080, whole, with no black edges and nothing cut off.":
        "✓ تحقق كامل: الصورة الواصلة إلى القراءة 1920 × 1080، كاملة، بلا حواف سوداء ولا اقتصاص.",
      "⚠ Not all of it could be checked (nothing wrong found):": "⚠ لم يكتمل التحقق (لا مشكلة ظاهرة):",
      "✗ Needs attention:": "✗ يحتاج انتباهًا:",
      "Off: the app works its own way (the part of the window chosen above).": "مطفأ: يعمل التطبيق بطريقته الأصلية («جزء من النافذة» المختار أعلاه).",
      "Turned off: you're choosing a part of the window by hand (the window keeps its size).": "أُطفئ الضبط لأنك تختار جزءًا من النافذة يدويًا (تبقى النافذة بحجمها الحالي).",
      "The setting could not be changed: {e}": "تعذّر تغيير الضبط: {e}",
      "The source isn't the Xbox window.": "المصدر ليس نافذة Xbox.",
      "The Xbox window is closed: open it with \"Open the Xbox player\".": "نافذة Xbox مغلقة: افتحها بزر «Open the Xbox player».",
      "The Xbox window is minimised.": "نافذة Xbox مصغّرة.",
      "The Xbox window is maximised: it isn't set while it is.": "نافذة Xbox مكبّرة: لا تُضبط ما دامت كذلك.",
      "The Xbox window is full screen: it isn't set while it is.": "نافذة Xbox بملء الشاشة: لا تُضبط ما دامت كذلك.",
      "The window's inner area isn't 1920 × 1080 yet.": "منطقة محتوى النافذة ليست 1920 × 1080 بعد.",
      "The window couldn't be kept at 1920 × 1080: Windows keeps another size (a screen too small?).": "تعذّر إبقاء النافذة 1920 × 1080: يفرض Windows حجمًا آخر (هل الشاشة أصغر؟).",
      "The cut in use isn't this setting's yet (the frame and the window don't agree yet).": "القص المستعمل الآن ليس قص هذا الضبط بعد (الإطار والنافذة لا يتفقان بعد).",
      "The capture library cuts rows off the picture's top at this screen scale.": "مكتبة الالتقاط تقطع صفوفًا من أعلى الصورة على مقياس الشاشة هذا.",
      "The picture the reading gets isn't 1920 × 1080.": "الصورة الواصلة إلى القراءة ليست 1920 × 1080.",
      "The page's view isn't 1920 × 1080.": "مساحة العرض في الصفحة ليست 1920 × 1080.",
      "Microsoft's page draws the stream with black edges: left {l}, top {t}, right {r}, bottom {b} px.": "صفحة Microsoft تعرض البث بحواف سوداء: يسار {l}، أعلى {t}، يمين {r}، أسفل {b} بكسل.",
      "Microsoft's page cuts part of the stream's picture off.": "صفحة Microsoft تقتطع جزءًا من صورة البث.",
      "Microsoft's page stretches the stream to another shape.": "صفحة Microsoft تمطّ صورة البث إلى شكل آخر.",
      "No stream video in the page now (not streaming yet?): the page couldn't be checked.": "لا فيديو بث في الصفحة الآن (لم يبدأ البث بعد؟): تعذّر التحقق من الصفحة.",
      "Microsoft's page couldn't be read: not checked.": "تعذّرت قراءة صفحة Microsoft: لم يُتحقق منها.",
      "The page hasn't been asked yet at this size.": "لم تُسأل الصفحة بعد بهذا الحجم.",
      "The picture is still: the finder couldn't check it. Play a moment, then press Check now.": "الصورة ساكنة: تعذّر التحقق بالكاشف. حرّك اللعبة لحظة ثم اضغط «تحقّق الآن».",
      "The finder didn't find the moving picture at the edges ({l}/{t}/{r}/{b} px): black edges, or a dark or still part of the scene there. Check again in a moving scene.":
        "لم يجد الكاشف الصورة المتحركة عند الحواف ({l}/{t}/{r}/{b} بكسل): قد تكون حواف سوداء، أو جزءًا مظلمًا أو ساكنًا من المشهد هناك. أعد التحقق في مشهد متحرك.",
      "The frames read haven't been checked with the finder yet at this cut.": "لم تُفحص إطارات القراءة بالكاشف بعد بهذا القص.",
      "Evidence of a problem (for field tests)": "أدلة المشكلات (للاختبار الميداني)",
      "Keeps the frames the app read in the last few seconds (in memory: about 3 a second) with what the TVs were sent. A moment marked — with the button below, or 🚩 on the home-network page on a phone — saves the 5 s before it and the 2 s after it in a folder of its own: each frame as the app read it, and each state the TVs were sent, to be lined up with the Xbox's own screenshots and photos of the TV by the time. Changes nothing the app reads or shows. Off by default.":
        "يحتفظ في الذاكرة بالإطارات التي قرأها التطبيق في آخر ثوانٍ (نحو 3 في الثانية) مع ما أُرسل إلى التلفاز. وعند تسجيل لحظة — بالزر أدناه أو بزر 🚩 في صفحة الشبكة المنزلية على الهاتف — يحفظ الثواني الخمس قبلها والثانيتين بعدها في مجلد خاص: كل إطار كما قرأه التطبيق، وكل حالة أُرسلت إلى التلفاز، لتُطابَق بالوقت مع لقطات Xbox وصور التلفاز. لا يغيّر شيئًا مما يقرؤه التطبيق أو يعرضه. مطفأ افتراضيًا.",
      "Mark a problem now": "سجّل مشكلة الآن",
      "Open the evidence folder": "افتح مجلد الأدلة",
      "Moment {n} marked: saving…": "سُجّلت اللحظة {n}: جارٍ الحفظ…",
      "Moment {n} saved ({frames} frames): {folder}": "حُفظت اللحظة {n} ({frames} إطارًا): {folder}",
      "Moment {n} could not be saved: {e}": "تعذّر حفظ اللحظة {n}: {e}",
      "Not marked: {e}": "لم تُسجَّل: {e}",
      "Save frames periodically (the original's tool)": "حفظ الإطارات دوريًا (أداة التطبيق الأصلي)",
      "The original's frame saver: a full-size PNG of the frame read every so often, into a new folder in Pictures\\VI Translator\\debug-frames each time it's turned on, with what the areas and the page showed — and, in this copy, what the TVs were sent (<frame>_tv.json). A few MB a frame: for short tests only.":
        "أداة حفظ الإطارات في التطبيق الأصلي: صورة PNG كاملة للإطار المقروء على فترات، في مجلد جديد داخل Pictures\\VI Translator\\debug-frames كلما فُعّلت، مع ما عرضته المناطق والصفحة — وفي هذه النسخة أيضًا ما أُرسل إلى التلفاز (<frame>_tv.json). بضعة ميغابايت للإطار: للاختبارات القصيرة فقط.",
      "Every (s)": "كل (ثانية)",
      "Open the frames folder": "افتح مجلد الإطارات",
      "Dialogue samples (to measure how complete the translation is)": "عيّنات منطقة الحوار (لقياس اكتمال الترجمة)",
      "Keeps a gray picture of the dialogue region whenever it changes (at most every 150 ms) — whether or not the app found or read its text — with an index of every frame, every gap and its cause, in a folder of its own on this PC: to measure afterwards what the app translated and showed, missed, showed late or got wrong. No video and no sound; nothing leaves the PC. About 1 GB an hour at 1080p. Off by default.":
        "يحفظ صورة رمادية لمنطقة الحوار كلما تغيّرت (مرة كل 150 مللي ثانية على الأكثر)، سواء وجد التطبيق نصها أو قرأه أم لا، مع فهرس لكل إطار ولكل فجوة وسببها، في مجلد خاص على هذا الجهاز: لتُقاس بها لاحقًا الأسطر التي ترجمها التطبيق وعرضها، وتلك التي فاتته أو تأخرت أو أخطأ فيها. بلا فيديو ولا صوت، ولا يخرج شيء من الجهاز. نحو 1 غيغابايت في الساعة بدقة 1080p. مطفأ افتراضيًا.",
      "The most the samples' folder may hold (GB; saving stops there, and while the disk has less than 2 GB free)": "أقصى ما يحفظه مجلد العيّنات (غيغابايت؛ يتوقف الحفظ عنده، وحين تقل المساحة الحرة على القرص عن 2 غيغابايت)",
      "Open the samples folder": "افتح مجلد العيّنات",
      "{saved} pictures ({mb} MB) this session; stretches not covered: {uncovered}": "{saved} صورة ({mb} ميغابايت) في هذه الجلسة؛ فترات غير مغطاة: {uncovered}",
      "Saving stopped: the samples' folder is at its limit": "توقف الحفظ: بلغ مجلد العيّنات حدّه الأقصى",
      "Saving stopped: less than 2 GB free on the disk": "توقف الحفظ: المساحة الحرة على القرص أقل من 2 غيغابايت",
      "Saving stopped for a while: the disk could not be written": "توقف الحفظ مؤقتًا: تعذّرت الكتابة على القرص",
      "The samples: {e}": "العيّنات: {e}",
    },
  };

  // The fork's words first, then the app's (window.t is the app's lookup: ui/i18n.js).
  const appT = window.t;
  window.t = (en, vars) => {
    const own = (WORDS[I18N.lang] || {})[en];
    if (own === undefined) return appT(en, vars);
    let s = own;
    if (vars) for (const [k, v] of Object.entries(vars)) s = s.split(`{${k}}`).join(String(v));
    return s;
  };

  // (on 2.0.3, this copy's Xbox parts come back phase by phase, each made for 2.0.3's own reading and proven first
  // (FORK.md): their sections drawn again as each comes back — the game pages' layer with phase 2, the Xbox window's
  // picture later; their switches stay in fork-settings.json as the player set them meanwhile)
  const LATER = { picture: true, xboxPages: false };
  const invoke = (...a) => window.__TAURI__.core.invoke(...a);
  const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
  let settings = null;
  const load = async () => {
    try {
      settings = await invoke("fork_settings_get");
    } catch (e) {
      settings = null;
    }
    return settings;
  };

  // ---- Show on → "Measurement (this copy)": a section of the fork's own, right after the app's Debugging
  // (in every build: Debugging is the original's and shows in development builds only), drawn again in the
  // window's language once the app has set it (it does after starting; a new language reloads the page)
  function measureSection() {
    let sec = document.getElementById("fork-measure");
    if (sec) return sec;
    sec = document.createElement("div");
    sec.id = "fork-measure";
    // (1.6.x: right after the original's Debugging section; 2.0.3 made Debugging a tab of its own, shown in development
    // builds only: the section is at the end of Show on)
    const debug = document.getElementById("debug-section");
    if (debug && debug.parentElement) debug.after(sec);
    else (document.getElementById("tab-show") || document.body).appendChild(sec);
    return sec;
  }
  let drawn = 0;
  async function drawMeasure() {
    const turn = ++drawn;
    const sec = measureSection();
    let s = settings,
      failed = null;
    if (!s) {
      try {
        s = settings = await invoke("fork_settings_get");
      } catch (e) {
        failed = e;
      }
    }
    if (turn !== drawn) return; // (drawn again meanwhile)
    const head = `<h3>${esc(t("Measurement (this copy)"))}</h3>
      <p class="muted small">${esc(t("This copy's (Xbox) tools to measure how the app reads, translates and shows each line, and what that costs the PC. They change nothing the app reads or shows."))}</p>`;
    if (!s) {
      sec.innerHTML = `${head}<div class="callout">${esc(t("The measurement tools could not be loaded: {e}", { e: failed }))}</div>`;
      return;
    }
    sec.innerHTML = `${head}
      <div class="form" id="fork-measure-form">
        <label class="check" style="color:var(--text);font-weight:600"><input type="checkbox" id="fork-log" ${s.line_log ? "checked" : ""}/> ${esc(t("Measurement log (a file per session)"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("Records what happens to each line read — first seen, sent to the translator, translated (and from where), shown, hidden, sent to and drawn on a TV — and why a line was lost. For measurements only: it changes nothing the app reads or shows. Off by default."))}</div>
        <div class="field"><label>${esc(t("Size of a log part (MB; a session goes on in a new part when one is full: nothing is deleted)"))}</label><div class="inline">
          <input type="number" id="fork-log-mb" min="16" max="64" step="1" value="${Number(s.line_log_mb) || 16}" style="width:6em" /></div></div>
        <button class="btn" id="fork-log-open">${esc(t("Open the log's folder"))}</button>
        <label class="check" style="color:var(--text);font-weight:600;margin-top:14px"><input type="checkbox" id="fork-ev" ${s.evidence ? "checked" : ""}/> ${esc(t("Evidence of a problem (for field tests)"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("Keeps the frames the app read in the last few seconds (in memory: about 3 a second) with what the TVs were sent. A moment marked — with the button below, or 🚩 on the home-network page on a phone — saves the 5 s before it and the 2 s after it in a folder of its own: each frame as the app read it, and each state the TVs were sent, to be lined up with the Xbox's own screenshots and photos of the TV by the time. Changes nothing the app reads or shows. Off by default."))}</div>
        <div class="inline" style="gap:8px;flex-wrap:wrap">
          <button class="btn" id="fork-ev-mark" ${s.evidence ? "" : "disabled"}>🚩 ${esc(t("Mark a problem now"))}</button>
          <button class="btn" id="fork-ev-open">${esc(t("Open the evidence folder"))}</button>
        </div>
        <div class="muted small" id="fork-ev-status" style="margin:0"></div>
        <label class="check" style="color:var(--text);font-weight:600;margin-top:14px"><input type="checkbox" id="fork-ds" ${s.dialogue_sampler ? "checked" : ""}/> ${esc(t("Dialogue samples (to measure how complete the translation is)"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("Keeps a gray picture of the dialogue region whenever it changes (at most every 150 ms) — whether or not the app found or read its text — with an index of every frame, every gap and its cause, in a folder of its own on this PC: to measure afterwards what the app translated and showed, missed, showed late or got wrong. No video and no sound; nothing leaves the PC. About 1 GB an hour at 1080p. Off by default."))}</div>
        <div class="field"><label>${esc(t("The most the samples' folder may hold (GB; saving stops there, and while the disk has less than 2 GB free)"))}</label><div class="inline">
          <input type="number" id="fork-ds-gb" min="0.5" max="64" step="0.5" value="${((Number(s.dialogue_sampler_mb) || 3072) / 1024).toFixed(1)}" style="width:6em" /></div></div>
        <button class="btn" id="fork-ds-open">${esc(t("Open the samples folder"))}</button>
        <div class="muted small" id="fork-ds-status" style="margin:0"></div>
        <label class="check" style="color:var(--text);font-weight:600;margin-top:14px"><input type="checkbox" id="fork-frames" ${document.getElementById("dbg-save")?.checked ? "checked" : ""}/> ${esc(t("Save frames periodically (the original's tool)"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("The original's frame saver: a full-size PNG of the frame read every so often, into a new folder in Pictures\\VI Translator\\debug-frames each time it's turned on, with what the areas and the page showed — and, in this copy, what the TVs were sent (<frame>_tv.json). A few MB a frame: for short tests only."))}</div>
        <div class="field"><label>${esc(t("Every (s)"))}</label><div class="inline">
          <input type="number" id="fork-frames-s" min="0.1" max="5" step="0.1" value="${((Number(document.getElementById("dbg-int")?.value) || 1000) / 1000).toFixed(1)}" style="width:6em" /></div></div>
        <button class="btn" id="fork-frames-open">${esc(t("Open the frames folder"))}</button>
      </div>`;
    const save = async (change) => {
      try {
        settings = await invoke("fork_settings_set", { value: { ...settings, ...change } });
      } catch (e) {
        alert(t("The fork's settings could not be saved: {e}", { e }));
      }
      const cb = sec.querySelector("#fork-log");
      if (cb && settings) cb.checked = !!settings.line_log;
      const mb = sec.querySelector("#fork-log-mb");
      if (mb && settings) mb.value = settings.line_log_mb;
    };
    sec.querySelector("#fork-log").addEventListener("change", (e) => save({ line_log: e.target.checked }));
    sec.querySelector("#fork-log-mb").addEventListener("change", (e) => save({ line_log_mb: Math.min(Math.max(Math.round(Number(e.target.value) || 16), 16), 64) }));
    sec.querySelector("#fork-log-open").addEventListener("click", () => invoke("fork_open_log_folder").catch(() => {}));
    // the evidence recorder (fork-settings.json: evidence)
    sec.querySelector("#fork-ev").addEventListener("change", async (e) => {
      await save({ evidence: e.target.checked });
      const on = !!(settings && settings.evidence);
      sec.querySelector("#fork-ev").checked = on;
      sec.querySelector("#fork-ev-mark").disabled = !on;
    });
    sec.querySelector("#fork-ev-mark").addEventListener("click", async () => {
      const st = sec.querySelector("#fork-ev-status");
      try {
        const n = await invoke("fork_evidence_mark");
        st.textContent = t("Moment {n} marked: saving…", { n });
      } catch (e) {
        st.textContent = t("Not marked: {e}", { e });
      }
    });
    sec.querySelector("#fork-ev-open").addEventListener("click", () => invoke("fork_open_evidence_folder").catch(() => {}));
    // the dialogue sampler (fork-settings.json: dialogue_sampler, dialogue_sampler_mb; src-tauri's fork_sampler.rs)
    sec.querySelector("#fork-ds").addEventListener("change", async (e) => {
      await save({ dialogue_sampler: e.target.checked });
      sec.querySelector("#fork-ds").checked = !!(settings && settings.dialogue_sampler);
      samplerStatus();
    });
    sec.querySelector("#fork-ds-gb").addEventListener("change", async (e) => {
      const mb = Math.min(Math.max(Math.round((Number(e.target.value) || 3) * 2) * 512, 512), 65536);
      await save({ dialogue_sampler_mb: mb });
      e.target.value = ((Number(settings && settings.dialogue_sampler_mb) || mb) / 1024).toFixed(1);
    });
    sec.querySelector("#fork-ds-open").addEventListener("click", () => invoke("fork_open_samples_folder").catch(() => {}));
    samplerStatus();
    // the original's frame saver, through its own controls (Debugging, hidden in release builds: its own saving)
    sec.querySelector("#fork-frames").addEventListener("change", (e) => {
      const cb = document.getElementById("dbg-save");
      if (!cb) return;
      cb.checked = e.target.checked;
      cb.dispatchEvent(new Event("change"));
    });
    sec.querySelector("#fork-frames-s").addEventListener("change", (e) => {
      const r = document.getElementById("dbg-int");
      if (!r) return;
      const ms = Math.min(Math.max(Math.round((Number(e.target.value) || 1) * 10) * 100, 100), 5000);
      e.target.value = (ms / 1000).toFixed(1);
      r.value = String(ms);
      r.dispatchEvent(new Event("input"));
    });
    sec.querySelector("#fork-frames-open").addEventListener("click", () => document.getElementById("dbg-open")?.click());
  }
  // the dialogue sampler's line under its switch: pictures saved this session, stretches not covered, why it stopped
  async function samplerStatus() {
    const st = document.getElementById("fork-ds-status");
    if (!st) return;
    let v = null;
    try {
      v = await invoke("fork_sampler_status");
    } catch (e) {
      v = null;
    }
    if (!v || !v.on) {
      st.textContent = v && v.error ? t("The samples: {e}", { e: v.error }) : "";
      return;
    }
    const why = { cap: "Saving stopped: the samples' folder is at its limit", floor: "Saving stopped: less than 2 GB free on the disk", err: "Saving stopped for a while: the disk could not be written" }[v.stopped];
    const line = t("{saved} pictures ({mb} MB) this session; stretches not covered: {uncovered}", { saved: v.saved || 0, mb: Math.round((v.bytes || 0) / 1048576), uncovered: v.uncovered || 0 });
    st.textContent = why ? `${t(why)} — ${line}` : v.error ? `${line} — ${t("The samples: {e}", { e: v.error })}` : line;
  }
  setInterval(() => {
    const st = document.getElementById("fork-ds-status");
    if (st && st.offsetParent !== null && settings && settings.dialogue_sampler) samplerStatus();
  }, 3000);
  // (a moment saved, or not: told where)
  try {
    window.__TAURI__.event.listen("fork-evidence", (e) => {
      const st = document.getElementById("fork-ev-status");
      const p = e.payload || {};
      if (st) st.textContent = p.error ? t("Moment {n} could not be saved: {e}", { n: p.n, e: p.error }) : t("Moment {n} saved ({frames} frames): {folder}", { n: p.n, frames: p.frames, folder: p.folder });
    });
  } catch (e) {}
  drawMeasure();
  new MutationObserver(() => drawMeasure()).observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });

  // ---- Source → "Game picture 1920 × 1080 (this copy)": under "Part of the window", for the Xbox window only
  const appCfg = () => {
    try {
      return cfg; // (app.js's settings: there once the app has started)
    } catch (e) {
      return null;
    }
  };
  let pic = null; // the last state the app sent (fork_picture_status)
  let picBusy = "";
  let picNote = "";
  function picSection() {
    let sec = document.getElementById("fork-picture");
    if (sec) return sec;
    const after = document.getElementById("source-part-hint") || document.getElementById("source-part");
    if (!after || !after.parentElement) return null;
    sec = document.createElement("div");
    sec.id = "fork-picture";
    sec.hidden = true;
    after.after(sec);
    sec.addEventListener("click", (e) => {
      if (e.target.closest("#fork-pic-toggle")) picSet(!(pic && pic.on));
      else if (e.target.closest("#fork-pic-check")) picCheck();
    });
    return sec;
  }
  const size = (v) => (v ? `${v[0]} × ${v[1]}` : t("none yet"));
  const why = (r, s) => {
    const m = (a) => (a || []).map((v) => Math.round(Number(v) || 0));
    const [pl, pt, pr, pb] = m(s.page && s.page.bars);
    const [il, it, ir, ib] = m(s.image && s.image.margins);
    return {
      not_source: () => t("The source isn't the Xbox window."),
      window_missing: () => t('The Xbox window is closed: open it with "Open the Xbox player".'),
      minimized: () => t("The Xbox window is minimised."),
      maximized: () => t("The Xbox window is maximised: it isn't set while it is."),
      fullscreen: () => t("The Xbox window is full screen: it isn't set while it is."),
      window_size: () => t("The window's inner area isn't 1920 × 1080 yet."),
      window_kept_other: () => t("The window couldn't be kept at 1920 × 1080: Windows keeps another size (a screen too small?)."),
      no_crop: () => t("The cut in use isn't this setting's yet (the frame and the window don't agree yet)."),
      rows_missing: () => t("The capture library cuts rows off the picture's top at this screen scale."),
      reader_size: () => t("The picture the reading gets isn't 1920 × 1080."),
      page_view: () => t("The page's view isn't 1920 × 1080."),
      page_bars: () => t("Microsoft's page draws the stream with black edges: left {l}, top {t}, right {r}, bottom {b} px.", { l: pl, t: pt, r: pr, b: pb }),
      page_cut: () => t("Microsoft's page cuts part of the stream's picture off."),
      page_stretched: () => t("Microsoft's page stretches the stream to another shape."),
      page_no_video: () => t("No stream video in the page now (not streaming yet?): the page couldn't be checked."),
      page_unreadable: () => t("Microsoft's page couldn't be read: not checked."),
      page_not_read: () => t("The page hasn't been asked yet at this size."),
      image_still: () => t("The picture is still: the finder couldn't check it. Play a moment, then press Check now."),
      image_margins: () => t("The finder didn't find the moving picture at the edges ({l}/{t}/{r}/{b} px): black edges, or a dark or still part of the scene there. Check again in a moving scene.", { l: il, t: it, r: ir, b: ib }),
      image_not_run: () => t("The frames read haven't been checked with the finder yet at this cut."),
    }[r];
  };
  function drawPicture() {
    if (LATER.picture) return;
    const sec = picSection();
    if (!sec) return;
    const c = appCfg();
    const show = !!(pic && pic.available && c && c.window_title === pic.title);
    sec.hidden = !show;
    if (!show) return;
    const s = pic;
    const same = (a, b) => !!a && !!b && a[0] === b[0] && a[1] === b[1];
    const ok = (good) => (good ? " ✓" : " ✗");
    // the stream's own resolution, and the picture the reading gets: told apart
    let stream = t("unknown");
    const p = s.page;
    if (p && p.stream) {
      stream = size(p.stream);
      const k = Number(p.scale);
      if (k && Math.abs(k - 1) <= 0.005) stream += ` · ${t("drawn one for one")}`;
      else if (k > 1) stream += ` · ${t("drawn ×{k} by Microsoft's player", { k: k.toFixed(2) })}`;
      else if (k > 0) stream += ` · ${t("drawn at {k} of its size by Microsoft's player", { k: `${Math.round(k * 100)}%` })}`;
    }
    const lines = [];
    lines.push(`<div><b>${esc(t("The stream's own resolution"))}:</b> ${esc(stream)}${s.page_age_s != null ? ` <span class="muted">${esc(t("(the page asked {s} s ago)", { s: s.page_age_s }))}</span>` : ""}</div>`);
    lines.push(`<div><b>${esc(t("The picture the reading gets, after the cut"))}:</b> ${esc(size(s.reader))}${s.on && s.reader ? ok(same(s.reader, s.target)) : ""}</div>`);
    if (s.window) {
      const w = s.window.inner;
      lines.push(
        `<div>${esc(
          s.raw && s.crop
            ? t("Xbox window: inner area {w} × {h} · frame captured {rw} × {rh} · cut {cw} × {ch} from ({x}, {y})", { w: w[0], h: w[1], rw: s.raw[0], rh: s.raw[1], cw: s.crop.w, ch: s.crop.h, x: s.crop.x, y: s.crop.y })
            : t("Xbox window: inner area {w} × {h}", { w: w[0], h: w[1] }),
        )}</div>`,
      );
    }
    // the verdict: never "all checked" from the sizes alone
    if (!s.on) lines.push(`<div>${esc(t("Off: the app works its own way (the part of the window chosen above)."))}</div>`);
    else {
      const head = { ok: "✓ All checked: the picture the reading gets is 1920 × 1080, whole, with no black edges and nothing cut off.", unverified: "⚠ Not all of it could be checked (nothing wrong found):", problem: "✗ Needs attention:" }[s.verdict];
      const reasons = (s.reasons || []).map((r) => why(r, s)).filter(Boolean).map((f) => `<li>${esc(f())}</li>`).join("");
      lines.push(`<div style="color:var(--text)"><b>${esc(t(head || ""))}</b>${reasons ? `<ul style="margin:4px 0 0 18px;padding:0">${reasons}</ul>` : ""}</div>`);
      if (s.image_age_s != null) lines.push(`<div class="muted">${esc(t("(the moving picture checked {s} s ago)", { s: s.image_age_s }))}</div>`);
    }
    if (s.changes) lines.push(`<div class="muted">${esc(t("Changes since the app started: the window's size {r} · the cut {c}", { r: s.changes.resizes, c: s.changes.crop }))}</div>`);
    if (picNote) lines.push(`<div class="muted">${esc(picNote)}</div>`);
    sec.innerHTML = `<div class="part-row">
        <div class="part-text"><b>${esc(t("Game picture 1920 × 1080 (this copy)"))}</b> <span id="fork-pic-state" class="muted small">· ${esc(t(s.on ? "on" : "off"))}</span></div>
        <button id="fork-pic-toggle" class="btn" ${picBusy ? "disabled" : ""}>${esc(t(s.on ? "Stop" : "Set to 1920 × 1080"))}</button>
        <button id="fork-pic-check" class="link" ${picBusy || !s.on ? "disabled" : ""}>${esc(t("Check now"))}</button>
      </div>
      <p class="muted small">${esc(t("Keeps the Xbox window's inner area at 1920 × 1080 (the stream's own size, nothing scaled by this app), cuts the frame read to it without the title bar and the window's frame, and does so again by itself — each time the window opens, or its size changes. Off: the app's own way (the part of the window chosen above)."))}</p>
      <div id="fork-pic-info" class="small" style="line-height:1.7">${picBusy ? `<div>${esc(t(picBusy))}</div>` : lines.join("")}</div>`;
  }
  async function picRefresh() {
    if (LATER.picture) return;
    try {
      pic = await invoke("fork_picture_status");
    } catch (e) {
      pic = null;
    }
    if (!picBusy) drawPicture();
  }
  async function picSet(on, keepSize = false) {
    picBusy = on ? "Setting the window and checking ... (keep the game moving)" : "";
    picNote = "";
    drawPicture();
    try {
      pic = await invoke("fork_picture_set", { on, keepSize });
    } catch (e) {
      picNote = t("The setting could not be changed: {e}", { e });
    }
    // (the measurement section's copy of the switches: saving it must not turn this one back)
    try {
      settings = await invoke("fork_settings_get");
    } catch (e) {}
    picBusy = "";
    drawPicture();
  }
  async function picCheck() {
    picBusy = "Checking ... (keep the game moving)";
    drawPicture();
    try {
      pic = await invoke("fork_picture_check");
    } catch (e) {}
    picBusy = "";
    drawPicture();
  }
  // a part of the window chosen by hand: the app's own way again (the window as it is)
  document.addEventListener(
    "click",
    (e) => {
      if (!e.target.closest || !e.target.closest("#source-part-choose, #source-part-clear")) return;
      if (!pic || !pic.on) return;
      picSet(false, true).then(() => {
        picNote = t("Turned off: you're choosing a part of the window by hand (the window keeps its size).");
        drawPicture();
      });
    },
    true,
  );
  // asked while the Source tab shows (the app asks the page meanwhile), now and then otherwise
  let picTick = 0;
  setInterval(() => {
    const tab = document.getElementById("tab-source");
    const seen = document.visibilityState === "visible" && tab && !tab.classList.contains("hidden");
    if (seen || ++picTick % 10 === 0) picRefresh();
  }, 1500);
  picRefresh();
  new MutationObserver(() => drawPicture()).observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });

  // ---- Game pages → "Game pages on Xbox (this copy)": above the game's own switches (app.js draws those in
  // #pages-form); whether the source is an Xbox as Source names it (core's fork/xbox_pages.rs: the app's own Xbox
  // player, "xbox:…", or its Xbox window). Not one of a built-in profile's own settings, which app.js locks in this
  // tab while one is in use: its switch stays the player's (data-keep, as the app's own show / hide switches)
  const XBOX_WINDOW = "Xbox — VI Translator";
  const xboxSource = (src) => typeof src === "string" && (src.startsWith("xbox:") || src === XBOX_WINDOW);
  function xboxPagesSection() {
    let sec = document.getElementById("fork-xbox-pages");
    if (sec) return sec;
    const form = document.getElementById("pages-form");
    if (!form || !form.parentElement) return null;
    sec = document.createElement("div");
    sec.id = "fork-xbox-pages";
    form.before(sec);
    sec.addEventListener("change", async (e) => {
      const key = e.target.closest("#fork-xbox-pages-on") ? "xbox_pages" : e.target.closest("#fork-xbox-fixes-off") ? "xbox_fixes_off" : e.target.closest("#fork-xbox-prompts") ? "xbox_prompts" : e.target.closest("#fork-xbox-vehicle") ? "xbox_vehicle" : e.target.closest("#fork-xbox-quick-clear") ? "subtitles_quick_clear" : e.target.closest("#fork-xbox-reading-hold") ? "subtitles_reading_hold" : e.target.closest("#fork-xbox-subs-first") ? "subtitles_first" : e.target.closest("#fork-xbox-misread") ? "subtitles_misread_filter" : e.target.closest("#fork-xbox-top-gone") ? "subtitles_top_gone" : null;
      if (!key) return;
      try {
        settings = await invoke("fork_settings_set", { value: { ...(settings || (await load()) || {}), [key]: e.target.checked } });
      } catch (err) {
        alert(t("The fork's settings could not be saved: {e}", { e: err }));
      }
      drawXboxPages();
    });
    return sec;
  }
  async function drawXboxPages() {
    if (LATER.xboxPages) return;
    const sec = xboxPagesSection();
    if (!sec) return;
    const s = settings || (await load());
    if (!s) return;
    const c = appCfg();
    const on = c && xboxSource(c.window_title);
    // (drawn again only when it changes: the page's language is set again now and then, and a switch drawn anew
    // under the pointer loses the click)
    const html = `<div class="form" style="margin:8px 0 14px">
        <label class="check" style="color:var(--text);font-weight:600"><input type="checkbox" id="fork-xbox-pages-on" data-keep ${s.xbox_pages ? "checked" : ""}/> ${esc(t("Game pages on Xbox (this copy)"))}: ${esc(t("Translate the game's pages on Xbox"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("The game's pages below, as the developer translates them, on an Xbox picture: its Back button Ⓑ, its picture's levels (dimmer whites, lighter dark bars, paler pink) and Xbox's buttons, never PlayStation's. Only while the source is an Xbox (the Xbox window or the app's own Xbox player). Off: the pages script as the original app has it."))}</div>
        <div class="small" id="fork-xbox-pages-now">${esc(on ? t("The source now is an Xbox: the layer is on with the switch.") : t("The source now isn't an Xbox: the pages as the original app reads them (the layer waits for an Xbox source)."))}</div>
        <label class="check look-sub"><input type="checkbox" id="fork-xbox-prompts" data-keep ${s.xbox_prompts ? "checked" : ""}/> ${esc(t("The interaction prompts at the bottom right (GREET Ⓐ, TAUNT Ⓧ…)"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("Each prompt's Arabic just left of it, with its own button, while the subtitles are read as usual. On an Xbox only, with the game pages on Xbox."))}</div>
        <label class="check look-sub"><input type="checkbox" id="fork-xbox-vehicle" data-keep ${s.xbox_vehicle ? "checked" : ""}/> ${esc(t("A vehicle's card (access, security, tracker…)"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("The card shown over BACK when a vehicle is looked at: drawn again just left of the game's, its titles and values translated, the vehicle's name and its icons as the game has them."))}</div>
        <label class="check look-sub"><input type="checkbox" id="fork-xbox-quick-clear" data-keep ${s.subtitles_quick_clear !== false ? "checked" : ""}/> ${esc(t("The dialogue's Arabic gone with its English (Clear after itself)"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("On an Xbox: a subtitle's Arabic goes once its English has been missing for Clear after, as set in Timing, not after the developer's floor of 250 ms, which kept it up about three reading passes after its English had gone. Turn it off if a subtitle's Arabic goes off and comes back while its English is still up: the developer's floor again."))}</div>
        <label class="check look-sub"><input type="checkbox" id="fork-xbox-reading-hold" data-keep ${s.subtitles_reading_hold !== false ? "checked" : ""}/> ${esc(t("The dialogue's Arabic kept up for its reading time"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("On an Xbox: when a subtitle's English goes and no line takes its place, its Arabic stays until it has been up long enough to read (15 characters a second, 1 s at the least), at most 1.5 s after the English went. The next line still goes up the moment it's ready, and a page still clears it at once. Off: it goes with its English, exactly as in the version before (9a05cff)."))}</div>
        <label class="check look-sub"><input type="checkbox" id="fork-xbox-subs-first" data-keep ${s.subtitles_first === true ? "checked" : ""}/> ${esc(t("Read the dialogue first on each frame (before the pages and the phone)"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("Off by default. On an Xbox: a new subtitle is read before the game's pages, the phone and the help box are looked for on the same frame, so its Arabic comes sooner; never while a page is up. Where the subtitles' area holds other text (a vehicle's card, a menu), the phone, the help box and the pause menu come later: leave it off unless trying it."))}</div>
        <label class="check look-sub"><input type="checkbox" id="fork-xbox-misread" data-keep ${s.subtitles_misread_filter !== false ? "checked" : ""}/> ${esc(t("Leave misread dialogue lines out"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("On an Xbox: a subtitle the reader misread on a frame it couldn't read well (\"staff Men be Hey no\" for \"Staff Member: Hey, no\": its name, marks and first word lost, the reader not sure of it, the memory not knowing it) isn't translated; the line is read again on the next frames. A line whose first word is whole, or with any mark, is never left out. Turn it off to have every reading translated, as the developer's."))}</div>
        <label class="check look-sub"><input type="checkbox" id="fork-xbox-top-gone" data-keep ${s.subtitles_top_gone !== false ? "checked" : ""}/> ${esc(t("A line of a dialogue block gone: its Arabic goes with it"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("On an Xbox: when a line of stacked subtitle lines leaves (the top one, as a rule), the lines left are a new block, their translation up at once. The developer's rules took them for the block still up, its top speaker's name faded out or a word of it not read, and the whole block's Arabic stayed (12-18's session: 3.9 s after the line had gone). Turn it off for the developer's rules."))}</div>
        <label class="check look-sub"><input type="checkbox" id="fork-xbox-fixes-off" data-keep ${s.xbox_fixes_off ? "checked" : ""}/> ${esc(t("Turn this copy's newest Xbox fixes off (to compare)"))}</label>
        <div class="muted small" style="margin:-6px 0 0">${esc(t("For a test only: the page's title, tabs and buttons kept while their picture is the same; a white button in a help line found at the stream's levels; a tab read wrong named by the ones beside it; the map's buttons with Xbox's own icons. Off (the usual): the fixes on."))}</div>
      </div>`;
    if (sec.dataset.drawn !== html) {
      sec.innerHTML = html;
      sec.dataset.drawn = html;
    }
  }
  drawXboxPages();
  new MutationObserver(() => drawXboxPages()).observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });
  // (the source chosen in Source: said again when the Game pages tab is opened)
  document.addEventListener("click", (e) => { if (e.target.closest && e.target.closest('[data-tab="pages"]')) drawXboxPages(); }, true);

  // ---- the update banner: an original version is only announced
  const bar = document.getElementById("update-bar");
  const announce = async () => {
    if (!bar || bar.classList.contains("hidden")) return;
    const s = settings || (await load());
    if (!s || s.install_upstream_updates) return;
    let version = "";
    try {
      version = ((await invoke("update_status")) || {}).version || "";
    } catch (e) {}
    const text = document.getElementById("update-text");
    const now = document.getElementById("update-now");
    if (text) text.textContent = t("Version {version} of the original app is out. This copy (Xbox) doesn't install it: its changes come merged into this copy's own builds.", { version });
    if (now) {
      now.textContent = t("Release page");
      now.disabled = false;
    }
  };
  if (bar) new MutationObserver(announce).observe(bar, { attributes: true, attributeFilter: ["class"] });
  // (before the app's own handler, which would try to install it)
  document.addEventListener(
    "click",
    (e) => {
      if (!e.target.closest || !e.target.closest("#update-now")) return;
      if (!settings || settings.install_upstream_updates) return;
      e.stopImmediatePropagation();
      e.preventDefault();
      invoke("fork_open_update_page").catch(() => {});
    },
    true,
  );
})();
