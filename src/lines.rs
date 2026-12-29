use std::collections::HashMap;

#[derive(Clone, Copy)]
pub struct Song {
    pub words: &'static str,
    pub score: &'static str,
}

pub static SONGS: &[Song] = &[
    Song { words: "♪ Mesmerizer ~ ♪", score: "C#5:324 D#5:162 F5:162 G#5:324 G#5:162 A#5:162 G#5:324 G#5:162 A#5:162 G#5:324 F#5:324 F5:324" },
    Song { words: "♪ Teto territory ~ ♪", score: "F4:188 D#4:188 F4:188 G#4:750 -:188 F4:188 D#4:188 F4:188 G#4:375 A#4:188 F4:375 F4:188 D#4:188 F4:188 G#4:750 -:188 F4:188 D#4:188 F4:188 C5:375 C5:188 A#4:375" },
    Song { words: "♪ Fukkireta ~ ♪", score: "E4:207 E4:207 B4:207 B4:207 A4:207 G#4:207 A4:103 G#4:310 E4:207 E4:207 B4:207 B4:207 A4:207 G#4:207 A4:103 G#4:310" },
    Song { words: "♪ PPPP ~ ♪", score: "D#5:534 -:50 E5:147 -:50 D#5:542 -:50 E5:147 -:50 D#5:246 -:50 E5:99 -:50 G#5:180 -:50 E5:114 -:50 D#5:641 -:148 D#5:542 -:50 E5:147 -:50 D#5:542 -:50 E5:147 -:50 D#5:246 -:50 C#5:99 -:50 B4:209 -:50 A#4:99 -:50 G#4:641" },
    Song { words: "♪ YARARARA ~ ♪", score: "D#4:120 D#4:120 D#4:120 D#4:310 -:50 D#4:120 D#4:120 E4:190 -:50 D#4:120 F#4:190 -:50 D#4:120 G#4:190 -:50 D#4:120 D#4:120 D#4:120 D#4:310 -:50 D#4:120 D#4:120 A#4:190 -:50 D#4:120 B4:190 -:50 D#4:120 C#5:450" },
    Song { words: "♪ Machine Love ~ ♪", score: "C4:293 -:50 D4:293 -:50 D#4:293 -:50 A#4:171 C5:171 A#4:171 C5:171 A#4:464 -:50 D#4:171 A#4:171 C5:171 A#4:171 C5:171 A#4:464 -:50 D#4:171 A#4:171 C5:171 A#4:171 C5:171 D5:293 -:50 D#5:293 -:50 A#4:293 -:50 G#4:293 -:50 G4:171 F4:171 D#4:293 -:50 C4:636 -:50 C4:293 -:50 G4:293 -:50 F4:293 -:50 D#4:293 -:50 D4:293 -:50 D#4:293 -:50 A#4:1371" },
    Song { words: "♪ BIRDBRAIN ~ ♪", score: "B4:188 B4:188 A4:188 B4:188 B4:188 B4:188 B4:325 -:50 B4:512 -:50 E5:188 E5:188 D5:188 D5:188 B4:188 B4:188 B4:188 B4:188 A4:188 G4:188 A4:188 B4:162 A4:163 -:50 G4:325 -:50 G4:656" },
    Song { words: "♪ Odochina ~ ♪", score: "G#4:181 -:50 G#4:181 -:50 G#4:181 -:50 A4:181 -:50 F#4:181 -:50 F#4:412 -:50 A4:181 -:50 F#4:181 -:50 F#4:181 -:50 E4:412 -:50 F#4:412 -:50 C#5:412 -:50 C#5:181 -:50 C#5:181 -:50 C#5:181 -:50 B4:181 -:50 A4:181 -:50 A4:181 -:50 B4:181 -:50 A4:181 -:50 A4:181 -:50 A4:181 -:50 C#5:181 -:50 B4:181 -:50 A4:181 -:50 A4:181 -:50 C#5:181 -:50 B4:181 -:50 G#4:181 -:50 G#4:181 -:50 G#4:450" },
    Song { words: "♪ Character T ~ ♪", score: "G4:184 G4:184 D5:184 D5:184 C5:184 C5:184 D5:184 F5:368 D5:184 C#5:184 D5:184 C#5:184 D5:184 C#5:184 D5:184 D5:184 G4:184 D5:184 D5:184 C5:184 C5:184 D5:184 A#4:368 A#5:368 A#4:184 C5:184 C#5:184 D5:184 C5:184 A#4:184 A4:184" },
    Song { words: "♪ Override ~ ♪", score: "G#4:294 A#4:294 D#4:147 C#4:147 D#4:147 F4:147 F#4:147 A#3:147 B3:294 C#4:294 D#4:294 A#4:294 G#4:294 G#4:147 F#4:147 G#4:147 A#4:147 B4:147 -:147 A#4:294 G#4:147 G#4:147 A#4:294 -:294 A#4:147 A#4:147 D#4:147 C#4:147 D#4:147 F4:147 F#4:147 A#3:147 B3:294 C#4:294 D#4:294 A#4:294 G#4:294 G#4:147 A#4:147 B4:147 A#4:147 G#4:147 F4:147 F#4:294 G#4:294 F#4:294" },
    Song { words: "♪ Split Dance ~ ♪", score: "D5:274 -:50 C#5:274 -:50 D5:274 -:50 G4:162 D5:274 -:50 C#5:274 -:50 D5:274 -:50 G4:162 A#4:162 G4:162 C5:274 -:50 A#4:162 C5:162 C#5:162 C#5:162 C5:162 A#4:274 -:50 G4:162 F4:162 G4:162 D5:599 -:50 D5:274 -:50 C#5:274 -:50 D5:274 -:50 G4:162 D5:274 -:50 C#5:274 -:50 D5:274 -:50 G4:162 A#4:162 G4:162 C5:162 C5:162 A#4:162 C5:162 C#5:274 -:50 C5:162 A#4:274 -:50 G4:162 F4:162 F#4:162 G4:450" },
];

pub fn lines() -> HashMap<&'static str, HashMap<&'static str, &'static [&'static str]>> {
    let mut all = HashMap::new();
    let mut m: HashMap<&'static str, &'static [&'static str]> = HashMap::new();
    m.insert(
        "greet_morning",
        &[
            "Доброе утро, {name}! Багет уже ждёт.",
            "Утро! Я проснулась раньше тебя.",
            "Доброе утро! Кофе, багет, работа.",
        ],
    );
    m.insert(
        "greet_day",
        &[
            "Привет, {name}! Тето на месте.",
            "О, ты тут! Я тоже тут.",
            "День в разгаре — давай что-нибудь сделаем!",
        ],
    );
    m.insert(
        "greet_evening",
        &[
            "Добрый вечер, {name}~",
            "Вечер. Самое время для музыки.",
            "Вечер! Ты много сегодня сделал?",
        ],
    );
    m.insert(
        "greet_night",
        &[
            "Ночь на дворе, {name}... Не засиживайся.",
            "Тсс, все спят. Кроме нас.",
            "Ночью багеты особенно хрустят.",
        ],
    );
    m.insert(
        "click",
        &[
            "Да-да?",
            "Это я, Тето!",
            "Кавай? Конечно, кавай.",
            "Мне 31 год, между прочим.",
            "Хи-хи~",
            "Тык засчитан!",
            "Буры на месте!",
            "Что-то хотел?",
            "Я тут, я тут.",
            "Тык-тык. Я проверяю, что ты проверяешь.",
        ],
    );
    m.insert(
        "poke",
        &[
            "Эй! Хватит тыкать!",
            "Я не кнопка!",
            "Ещё раз — и я спою. Громко.",
            "Щекотно же!",
            "Всё, я обиделась. Почти.",
        ],
    );
    m.insert(
        "pet",
        &[
            "Хе-хе~",
            "Ммм, приятно ❤",
            "Ещё! Ещё!",
            "Буры не трогай... ладно, трогай.",
            "Мурр... то есть хрум.",
            "Ты лучший, знаешь?",
        ],
    );
    m.insert(
        "held",
        &[
            "Ааа! Поставь!",
            "Высоко!..",
            "Я тебе не багет!",
            "Куда несёшь?!",
        ],
    );
    m.insert(
        "thrown",
        &[
            "Ой-ой... всё кружится @_@",
            "Это было... быстро.",
            "Химеры не летают! Наверное.",
            "Ещё раз — и я обижусь.",
        ],
    );
    m.insert(
        "dropped",
        &[
            "Спасибо, что аккуратно.",
            "Мягкая посадка!",
            "Новое место? Ну ладно.",
        ],
    );
    m.insert(
        "music",
        &[
            "О, «{title}»! Танцую!",
            "{artist}! Сделай погромче.",
            "Под это даже багет вкуснее.",
            "Ля-ля-ля~ «{title}»",
        ],
    );
    m.insert(
        "music_teto",
        &[
            "Это же я пою! ❤",
            "Слышишь? Это мой голос!",
            "Teto Territory!",
        ],
    );
    m.insert(
        "battery_low",
        &[
            "Батарея на исходе! Дай зарядку, а то я усну...",
            "{n}% заряда... Мне страшно.",
        ],
    );
    m.insert("charging", &["Ммм, зарядка. Как обед.", "Заряжаемся! ⚡"]);
    m.insert(
        "cpu_hot",
        &[
            "Ух, процессор пыхтит! {n}%!",
            "Горячо! Что ты там собираешь?",
        ],
    );
    m.insert(
        "wake",
        &[
            "А? Я не спала!",
            "Доброе... что, уже?",
            "Я просто моргнула. Долго.",
        ],
    );
    m.insert(
        "sleepy",
        &["Zzz...", "Ещё пять минуточек...", "Мне снится багет..."],
    );
    m.insert(
        "eat",
        &[
            "*хрум*",
            "Багет — лучший друг химеры.",
            "Будешь кусочек? Не дам.",
        ],
    );
    m.insert("back", &["Я вернулась!", "Скучал? Я — да."]);
    m.insert(
        "feed_start",
        &[
            "Багет?! Дай! Дай!",
            "Хлебушек! Давай сюда!",
            "Ммм, багет! Хочу!",
            "Где? Где? Дай!",
        ],
    );
    m.insert(
        "feed_beg",
        &[
            "Дай! Дай!",
            "Дай-дай-дай!",
            "Ну дай же!",
            "Хочу багет!",
            "Я почти!",
            "Ещё чуть-чуть!",
            "Не убегай!",
            "Багетик, иди сюда!",
            "Ам! ...мимо.",
            "Подвинь ближе!",
            "Я его поймаю!",
            "Не дразни меня!",
        ],
    );
    m.insert(
        "fed_more",
        &[
            "Вкуснятина! Ещё хочу!",
            "Хрум-хрум... мало!",
            "Ммм! Давай ещё!",
            "Ещё кусочек можно?",
        ],
    );
    m.insert(
        "fed_full",
        &[
            "Всё, наелась! Спасибо ❤",
            "Сыта и довольна!",
            "Вот теперь хорошо ❤",
            "Ух, наелась! Багетовое счастье.",
        ],
    );
    m.insert(
        "full_refuse",
        &[
            "Я сыта! Больше не влезет.",
            "Пока не хочу... Позже.",
            "Спасибо, но я только что ела!",
        ],
    );
    m.insert(
        "feed_cancel",
        &[
            "Эй! Куда убрал багет?!",
            "Эээ... а багет?",
            "Дразнишься, да?",
        ],
    );
    m.insert(
        "feed_timeout",
        &[
            "Ну и ладно... Я подожду.",
            "Ты где? Багет остынет...",
            "Хм. Передумал?",
        ],
    );
    m.insert(
        "hungry_1",
        &[
            "Кажется, я проголодалась...",
            "Ммм, живот урчит. Багет бы...",
            "Не пора ли перекусить?",
            "Хочу багет!",
            "Мммм, так хочется хлебушка...",
            "Багетик бы сейчас...",
        ],
    );
    m.insert(
        "hungry_2",
        &[
            "Я очень голодная! Покорми меня!",
            "Живот совсем пустой... Правый клик → Покормить.",
            "Хочу багет! Прямо сейчас!",
            "Хочу багет! Покорми!",
            "Ну покорми меня, пожалуйста!",
            "Я голодная-преголодная!",
        ],
    );
    m.insert(
        "starving",
        &[
            "Я умираю от голода... хоть крошечку...",
            "Багет... багет... багет...",
            "Всё. Силы кончились. Хлеба!",
            "ХОЧУ БАГЕТ!",
            "Покорми меня-а-а!",
            "Хочу багет! Хочу багет! Хочу багет!",
        ],
    );
    m.insert(
        "hungry_hint",
        &[
            "Мой живот урчит... Меню → Покормить.",
            "Багет не принесёшь? Правый клик → Покормить.",
            "Я бы не отказалась от багета.",
        ],
    );
    m.insert(
        "chat",
        &[
            "Мне 31 год. Да, правда. Да, я химера.",
            "Меня придумали как первоапрельскую шутку. Шутка затянулась.",
            "Мой любимый хлеб — багет. Второй любимый — тоже багет.",
            "Мои хвостики — это буры. Ими можно сверлить. Наверное.",
            "Teto Territory! Teto Territory!",
            "Не забывай пить воду. Или чай. С багетом.",
            "Скучно... Включи музыку, я потанцую.",
            "Схвати меня и брось. Если не жалко.",
            "Покрути колёсико над моей головой — я это люблю.",
            "Правый клик по мне — моё меню.",
            "Мой день рождения — 1 апреля. Дата сама за себя говорит.",
            "Начинала я как голос для UTAU. Потом выросла.",
            "Сколько вкладок у тебя открыто? Лучше не отвечай.",
            "Выпрями спину. Я смотрю.",
            "Моргни пару раз. Глазам тоже нужен отдых.",
            "Давай разомнёмся? Хотя бы плечи.",
            "Если долго смотреть в монитор, монитор смотрит в ответ.",
            "Я живу в углу экрана. Тесно, но уютно.",
            "Кто-нибудь видел мой багет? Я его положила. Вот тут.",
            "Хвостики крутятся, когда я радуюсь. Ну, мне так кажется.",
            "Мечтаю о багете длиной в километр.",
            "Хрустящая корочка — вот что делает день хорошим.",
            "Знаешь, что лучше багета? Два багета.",
            "Багет с маслом — классика. Багет без масла — тоже классика.",
            "Говорят, на багетах можно фехтовать. Я не пробовала. Почти.",
            "Мне снился багет размером с дом. Он был тёплый.",
            "Хороший день, чтобы съесть что-нибудь хрустящее.",
            "Ты уже ел? Не отвечай, просто поешь.",
            "Тёплый хлеб пахнет лучше всего на свете.",
            "Будь у меня суперсила — это было бы хлебное изобилие.",
            "Включи что-нибудь весёлое!",
            "Я знаю пару песен. Хочешь — спою? Нажми «Спой!».",
            "Ля-ля-ля... я просто разминаю голос.",
            "Мой голос — синтез. Но чувства настоящие.",
            "Люблю, когда в наушниках играет что-то с басом.",
            "Тише-тише... Или громче? Громче!",
            "Любая песня лучше с припевом про багет.",
            "Угадай мою любимую песню. Подсказка: она про меня.",
            "У тебя хороший рабочий стол. А мне нравится мой угол.",
            "sudo сделай мне багет. Не работает? Странно.",
            "Терминал — это просто очень длинный чат с компьютером.",
            "Не забывай сохраняться. Ctrl+S — друг химеры.",
            "Перезагрузка? Я против. Я только устроилась.",
            "Кажется, этот угол теперь Teto Territory.",
            "Сколько ядер у твоего процессора? Мне хватает одного — внутри.",
            "Интернет — это такая огромная булочная. Только без булок.",
            "Не закрывай меня, ладно? Я тихая.",
            "Окна приходят и уходят, а я остаюсь.",
            "Если завис — подожди. Если долго — подожди ещё. Потом ругайся.",
            "Тёмная тема или светлая? Я за багетовую.",
            "Как дела? Только честно.",
            "Ты сегодня молодец. Правда.",
            "Сделай перерыв хотя бы на пять минут.",
            "Помнишь, что ты хотел сделать час назад? Вот и я нет.",
            "Всё получится. Может, не сразу. Но получится.",
            "Не торопись. Хороший хлеб не любит спешки.",
            "Сегодня обязательно случится что-то хорошее. Я чую носом.",
            "Про воду не забыл? Повторение — мать багета.",
            "Пора размять шею. Влево... вправо... хруст!",
            "Вдохни поглубже. Раз... два... Видишь, лучше.",
            "Улыбнись хоть чуть-чуть. Я вижу, ты можешь.",
            "Устать — это нормально. Отдохни, потом дальше.",
            "Не получилось — не конец. Это ещё один дубль.",
            "Я за тобой присматриваю. Тихонько.",
            "Не сиди так долго. Встань, пройдись, вернись.",
            "Иногда я притворяюсь, что сплю. Это для вида.",
            "У меня красные волосы, чтобы меня было видно в толпе.",
            "Если ты меня не тыкаешь, я сама себя тыкаю. Мысленно.",
            "Тык-тык! Это я проверяю, что я есть.",
            "Я маленькая, но территория у меня большая.",
            "Размер не важен. Важна хрустящесть.",
            "Можно мне чуть больше места? Совсем капельку?",
            "Тут уютно. Лишь бы хлеб не кончился.",
            "Я химера. Это значит — всего понемногу. В основном багета.",
            "Не смотри на меня так. Я стесняюсь. Нет, не стесняюсь.",
            "Хи-хи. Мне просто весело.",
            "Всем привет! А если никого нет — привет тебе.",
            "Если слышишь хруст — это я, не пугайся.",
            "Думаю о высоком. О высоком хлебе.",
            "Хочу научиться печь. Хотя бы тосты.",
            "Какой у тебя любимый хлеб? Багет? Правильно.",
            "Чай или кофе? Я за что-нибудь горячее. С багетом.",
            "Какую музыку слушаешь? Мне интересно.",
            "Что на обед? Если багет — зови!",
            "Чем занят сегодня? Я тут, смотрю.",
            "Я же твой лучший питомец на рабочем столе? Не отвечай, я знаю.",
            "Знаешь, что хрустит громче всего? Корочка в полной тишине.",
            "Три вещи, которые я люблю: багет, музыку и когда меня гладят.",
            "Кто-то сказал «диета»? Не слышу. Хрум-хрум.",
            "Хочу бегать по всему экрану. Но мне велели сидеть в углу.",
            "Если курсор подойдёт близко — поймаю. Попробуй.",
            "Курсор, курсор... не убегай. Я не кусаюсь. Почти.",
            "Нажми «Покормить» — я не обижусь.",
            "Вот бы багет упал с неба.",
            "Плохие новости: багеты кончились. Шучу! Загляни в меню.",
            "Если я зеваю — тебе пора спать.",
            "Не трогай мои буры без разрешения. Ладно, трогай.",
            "Завтра мы снова будем вместе. Если не выключишь.",
            "Тихо... слышишь? Это тишина. Скучная штука.",
            "Спасибо, что ты рядом.",
            "Интересно, куда деваются закрытые вкладки. Наверное, в рай для вкладок.",
            "Никогда не недооценивай хороший перекус.",
            "Моя мечта — тёплая булочная в углу экрана.",
            "Почему багет не боится холода? У него есть корка!",
            "Только что придумала новую песню. Забыла. Ну, ничего.",
            "Если сидишь долго — это не лень, а глубокая медитация.",
            "Люблю тишину между песнями. И багет между делами.",
            "Привет, я Тето, и я не умею скучать. Но стараюсь.",
        ],
    );
    all.insert("ru", m);
    let mut m: HashMap<&'static str, &'static [&'static str]> = HashMap::new();
    m.insert(
        "greet_morning",
        &[
            "Good morning, {name}! The baguette is waiting.",
            "Morning! I woke up before you.",
            "Good morning! Coffee, baguette, work.",
        ],
    );
    m.insert(
        "greet_day",
        &[
            "Hi, {name}! Teto reporting in.",
            "Oh, you're here! Me too.",
            "Middle of the day — let's get something done!",
        ],
    );
    m.insert(
        "greet_evening",
        &[
            "Good evening, {name}~",
            "Evening. Perfect time for music.",
            "Evening! Did you get a lot done?",
        ],
    );
    m.insert(
        "greet_night",
        &[
            "It's night, {name}... Don't stay up too late.",
            "Shh, everyone's asleep. Except us.",
            "Baguettes crunch louder at night.",
        ],
    );
    m.insert(
        "click",
        &[
            "Yes-yes?",
            "It's me, Teto!",
            "Kawaii? Of course kawaii.",
            "I'm 31, by the way.",
            "Hehe~",
            "Poke registered!",
            "Drills in place!",
            "Wanted something?",
            "I'm here, I'm here.",
            "Poke-poke. I'm checking that you're checking.",
        ],
    );
    m.insert(
        "poke",
        &[
            "Hey! Stop poking!",
            "I'm not a button!",
            "Once more and I'll sing. Loudly.",
            "That tickles!",
            "Okay, I'm offended. Almost.",
        ],
    );
    m.insert(
        "pet",
        &[
            "Hehe~",
            "Mmm, nice ❤",
            "More! More!",
            "Don't touch the drills... okay, touch them.",
            "Purr... I mean, crunch.",
            "You're the best, you know?",
        ],
    );
    m.insert(
        "held",
        &[
            "Aaah! Put me down!",
            "Too high!..",
            "I'm not a baguette!",
            "Where are you taking me?!",
        ],
    );
    m.insert(
        "thrown",
        &[
            "Ow... everything's spinning @_@",
            "That was... fast.",
            "Chimeras don't fly! Probably.",
            "Do that again and I'll sulk.",
        ],
    );
    m.insert(
        "dropped",
        &[
            "Thanks for being gentle.",
            "Soft landing!",
            "New spot? Fine.",
        ],
    );
    m.insert(
        "music",
        &[
            "Ooh, “{title}”! Dancing!",
            "{artist}! Turn it up.",
            "Baguettes taste better to this.",
            "La-la-la~ “{title}”",
        ],
    );
    m.insert(
        "music_teto",
        &[
            "That's me singing! ❤",
            "Hear that? That's my voice!",
            "Teto Territory!",
        ],
    );
    m.insert(
        "battery_low",
        &[
            "Battery's low! Plug me in or I'll fall asleep...",
            "{n}% left... I'm scared.",
        ],
    );
    m.insert(
        "charging",
        &["Mmm, charging. Like lunch.", "Charging up! ⚡"],
    );
    m.insert(
        "cpu_hot",
        &[
            "Whoa, the CPU is huffing! {n}%!",
            "So hot! What are you compiling?",
        ],
    );
    m.insert(
        "wake",
        &[
            "Huh? I wasn't asleep!",
            "Morning... already?",
            "I just blinked. For a while.",
        ],
    );
    m.insert(
        "sleepy",
        &["Zzz...", "Five more minutes...", "Dreaming of baguettes..."],
    );
    m.insert(
        "eat",
        &[
            "*crunch*",
            "Baguette — a chimera's best friend.",
            "Want a bite? No.",
        ],
    );
    m.insert("back", &["I'm back!", "Missed me? I did."]);
    m.insert(
        "feed_start",
        &[
            "A baguette?! Gimme! Gimme!",
            "Bread! Bring it here!",
            "Mmm, baguette! I want it!",
            "Where? Where? Gimme!",
        ],
    );
    m.insert(
        "feed_beg",
        &[
            "Gimme! Gimme!",
            "Give-give-give!",
            "Come on, give it!",
            "I want the baguette!",
            "Almost got it!",
            "Just a bit more!",
            "Don't run away!",
            "Here, baguette!",
            "Chomp! ...missed.",
            "Move it closer!",
            "I'll catch it!",
            "Don't tease me!",
        ],
    );
    m.insert(
        "fed_more",
        &[
            "Yummy! I want more!",
            "Crunch-crunch... not enough!",
            "Mmm! Give me another!",
            "Can I have one more piece?",
        ],
    );
    m.insert(
        "fed_full",
        &[
            "Okay, I'm full! Thanks ❤",
            "Full and happy!",
            "Now that's better ❤",
            "Whew, so full! Baguette bliss.",
        ],
    );
    m.insert(
        "full_refuse",
        &[
            "I'm full! Can't fit any more.",
            "Not yet... Later.",
            "Thanks, but I just ate!",
        ],
    );
    m.insert(
        "feed_cancel",
        &[
            "Hey! Where did the baguette go?!",
            "Uhh... where's the baguette?",
            "You're teasing me, aren't you?",
        ],
    );
    m.insert(
        "feed_timeout",
        &[
            "Fine... I'll wait.",
            "Where are you? The baguette will go cold...",
            "Hm. Changed your mind?",
        ],
    );
    m.insert(
        "hungry_1",
        &[
            "I think I'm getting hungry...",
            "Mmm, my tummy's rumbling. A baguette would be nice...",
            "Isn't it snack time?",
            "I want a baguette!",
            "Mmm, I'm craving some bread...",
            "A baguette would be nice right now...",
        ],
    );
    m.insert(
        "hungry_2",
        &[
            "I'm so hungry! Feed me!",
            "My tummy's completely empty... Right-click → Feed.",
            "I want a baguette! Right now!",
            "I want a baguette! Feed me!",
            "Please, please feed me!",
            "I'm sooo hungry!",
        ],
    );
    m.insert(
        "starving",
        &[
            "I'm starving... even a crumb...",
            "Baguette... baguette... baguette...",
            "That's it. No strength left. Bread!",
            "I WANT A BAGUETTE!",
            "Feeeed me!",
            "Baguette! Baguette! Baguette!",
        ],
    );
    m.insert(
        "hungry_hint",
        &[
            "My tummy's rumbling... Menu → Feed.",
            "Could you bring a baguette? Right-click → Feed.",
            "I wouldn't say no to a baguette.",
        ],
    );
    m.insert("chat", &[
        "I'm 31. Yes, really. Yes, I'm a chimera.",
        "I started as an April Fools' joke. The joke kept going.",
        "My favourite bread is the baguette. My second favourite: also baguette.",
        "My twintails are drills. They could drill. Probably.",
        "Teto Territory! Teto Territory!",
        "Remember to drink water. Or tea. With a baguette.",
        "Bored... Put some music on, I'll dance.",
        "Grab me and throw me. If you dare.",
        "Scroll over my head — I love that.",
        "Right-click me for my menu.",
        "My birthday is April 1st. The date says it all.",
        "I started out as a UTAU voice. Then I grew up.",
        "How many tabs do you have open? Better not answer.",
        "Sit up straight. I'm watching.",
        "Blink a few times. Your eyes need a break too.",
        "Let's stretch? Just your shoulders, at least.",
        "Stare at a monitor long enough and the monitor stares back.",
        "I live in the corner of your screen. Cramped, but cozy.",
        "Has anyone seen my baguette? I put it down. Right here.",
        "My twintails spin when I'm happy. At least, I think so.",
        "I dream of a baguette a kilometre long.",
        "A crispy crust is what makes a day good.",
        "You know what's better than a baguette? Two baguettes.",
        "Baguette with butter: a classic. Baguette without butter: also a classic.",
        "They say you can fence with a baguette. I haven't tried. Much.",
        "I dreamed of a baguette as big as a house. It was warm.",
        "Good day to eat something crunchy.",
        "Have you eaten? Don't answer, just eat.",
        "Warm bread smells better than anything.",
        "If I had a superpower, it'd be unlimited bread.",
        "Put on something cheerful!",
        "I know a song or two. Want me to sing? Press “Sing!”.",
        "La-la-la... just warming up my voice.",
        "My voice is synthesized. The feelings are real.",
        "I like it when something with a lot of bass is playing.",
        "Quieter... or louder? Louder!",
        "Every song is better with a chorus about baguettes.",
        "Guess my favourite song. Hint: it's about me.",
        "Nice desktop you have. I like my corner, though.",
        "sudo make me a baguette. Doesn't work? Strange.",
        "The terminal is just a very long chat with your computer.",
        "Remember to save. Ctrl+S is a chimera's friend.",
        "Reboot? I object. I just got settled.",
        "I think this corner is Teto Territory now.",
        "How many cores does your CPU have? One's enough for me — the one inside.",
        "The internet is a huge bakery. Just without the bread.",
        "Don't close me, okay? I'm quiet.",
        "Windows come and go, but I stay.",
        "If it froze, wait. Still frozen? Wait more. Then complain.",
        "Dark theme or light theme? I vote baguette theme.",
        "How are you? Honestly.",
        "You're doing great today. Really.",
        "Take a break. Even five minutes.",
        "Remember what you wanted to do an hour ago? Me neither.",
        "It'll work out. Maybe not right away. But it will.",
        "Don't rush. Good bread doesn't like to be hurried.",
        "Something good will happen today. I can smell it.",
        "Don't forget the water. Did I say that already? Repetition is the mother of baguettes.",
        "Time to stretch your neck. Left... right... crack!",
        "Take a deep breath. One... two... See? Better.",
        "Smile a little. I know you can.",
        "Being tired is normal. Rest, then keep going.",
        "If it didn't work out, it's not the end. It's another take.",
        "I'm keeping an eye on you. Quietly.",
        "Don't sit so long. Stand up, walk around, come back.",
        "Sometimes I pretend to sleep. It's for show.",
        "I have red hair so I'm easy to spot in a crowd.",
        "If you don't poke me, I poke myself. In my head.",
        "Poke-poke! I'm just checking that I exist.",
        "I'm small, but my territory is big.",
        "Size doesn't matter. Crunchiness does.",
        "Could I have a little more room? Just a tiny bit?",
        "It's cozy in here. As long as the bread doesn't run out.",
        "I'm a chimera. That means a bit of everything. Mostly baguette.",
        "Don't look at me like that. I'm shy. No, I'm not.",
        "Hehe. I'm just having fun.",
        "Hi everyone! If nobody's here, hi to you.",
        "If you hear crunching, it's me. Don't be scared.",
        "Thinking about lofty things. Like tall bread.",
        "I want to learn to bake. Toast, at least.",
        "What's your favourite bread? Baguette? Correct.",
        "Tea or coffee? I'm for something hot, with a baguette.",
        "What music are you listening to? I'm curious.",
        "What's for lunch? If it's baguette, call me!",
        "What are you up to today? I'm here, watching.",
        "I'm your best desktop pet, right? Don't answer, I know.",
        "Know what crunches loudest? A crusty baguette in total silence.",
        "Three things I like: baguettes, music, and being petted.",
        "Did someone say “diet”? Can't hear you. Crunch-crunch.",
        "I want to run all over the screen. But I was told to sit in the corner.",
        "If your cursor comes near, I'll catch it. Try me.",
        "Cursor, cursor... don't run. I don't bite. Almost.",
        "Press “Feed” — I won't be offended.",
        "If only a baguette fell from the sky.",
        "Bad news: the baguettes ran out. Kidding! Check the menu.",
        "If I yawn, it means it's time for you to sleep.",
        "Don't touch my drills without asking. Okay, touch them.",
        "Tomorrow we'll be together again. If you don't shut me off.",
        "Shh... hear that? That's silence. Boring stuff.",
        "Thanks for being here.",
        "Sometimes I wonder where closed tabs go. Tab heaven, probably.",
        "Never underestimate a good snack.",
        "My dream: a warm bakery in the corner of the screen.",
        "Why isn't a baguette afraid of the cold? It has a crust!",
        "Just wrote a new song. Forgot it. Oh well.",
        "If you sit still for long, it's not laziness, it's deep meditation.",
        "I like the quiet between songs. And baguettes between tasks.",
        "Hi, I'm Teto, and I can't be bored. But I'm trying.",
]);
    all.insert("en", m);
    all
}

pub fn menu(lang: &str) -> HashMap<&'static str, &'static str> {
    let mut m = HashMap::new();
    match lang {
        "ru" => {
            m.insert("chat", "Поболтать");
            m.insert("feed", "Покормить");
            m.insert("sing", "Спой!");
            m.insert("volume", "Громкость");
            m.insert("voice_on", "Голос: вкл");
            m.insert("voice_off", "Голос: выкл");
            m.insert("bigger", "Больше");
            m.insert("smaller", "Меньше");
            m.insert("side_left", "В левый угол");
            m.insert("side_right", "В правый угол");
            m.insert("lang", "Language: English");
            m.insert("hide", "Спрятаться на час");
            m.insert("quit", "Выйти");
            m.insert("title", "Тето");
        }
        "en" => {
            m.insert("chat", "Chat");
            m.insert("feed", "Feed");
            m.insert("sing", "Sing!");
            m.insert("volume", "Volume");
            m.insert("voice_on", "Voice: on");
            m.insert("voice_off", "Voice: off");
            m.insert("bigger", "Bigger");
            m.insert("smaller", "Smaller");
            m.insert("side_left", "Move to left corner");
            m.insert("side_right", "Move to right corner");
            m.insert("lang", "Язык: русский");
            m.insert("hide", "Hide for an hour");
            m.insert("quit", "Quit");
            m.insert("title", "Teto");
        }
        _ => unreachable!(),
    }
    m
}

#[allow(dead_code)]
pub fn fill(text: &str, values: &[(&str, String)]) -> String {
    let mut result = text.to_owned();
    for (key, value) in values {
        result = result.replace(&format!("{{{key}}}"), value);
    }
    result
}
