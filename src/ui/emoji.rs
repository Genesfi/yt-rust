use egui::{
    Align, Align2, Color32, CursorIcon, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense,
    Stroke, pos2, vec2,
};

use crate::model::{LiveChatEmote, LiveChatEmoteCategory};
use crate::theme::{self, icon};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StandardEmojiGroup {
    Smileys,
    Gestures,
    Hearts,
    Animals,
    Food,
    Activities,
    Symbols,
}

impl StandardEmojiGroup {
    pub const ALL: [Self; 7] = [
        Self::Smileys,
        Self::Gestures,
        Self::Hearts,
        Self::Animals,
        Self::Food,
        Self::Activities,
        Self::Symbols,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Smileys => crate::i18n::t("emoji.groups.smileys"),
            Self::Gestures => crate::i18n::t("emoji.groups.gestures"),
            Self::Hearts => crate::i18n::t("emoji.groups.hearts"),
            Self::Animals => crate::i18n::t("emoji.groups.animals"),
            Self::Food => crate::i18n::t("emoji.groups.food"),
            Self::Activities => crate::i18n::t("emoji.groups.activities"),
            Self::Symbols => crate::i18n::t("emoji.groups.symbols"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StandardEmoji {
    pub ch: &'static str,
    pub noto_code: &'static str,
    pub keywords: &'static str,
    pub group: StandardEmojiGroup,
}

pub(crate) fn noto_emoji_url(noto_code: &str) -> String {
    format!("https://fonts.gstatic.com/s/e/notoemoji/latest/{noto_code}/72.png")
}

pub(crate) const STANDARD_EMOJIS: &[StandardEmoji] = &[
    // Smileys & People
    StandardEmoji { ch: "😀", noto_code: "1f600", keywords: "grinning smile happy senyum", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😃", noto_code: "1f603", keywords: "smiley happy grin senyum", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😄", noto_code: "1f604", keywords: "smile laugh happy ketawa", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😁", noto_code: "1f601", keywords: "grin beaming teeth nyengir", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😆", noto_code: "1f606", keywords: "laughing xd wkwk ketawa", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😅", noto_code: "1f605", keywords: "sweat smile nervous awkward", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤣", noto_code: "1f923", keywords: "rofl lol lmao ngakak wkwk ketawa", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😂", noto_code: "1f602", keywords: "joy tears laugh lol ngakak wkwk", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🙂", noto_code: "1f642", keywords: "slightly smiling ok senyum", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🙃", noto_code: "1f643", keywords: "upside down sarcasm", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😉", noto_code: "1f609", keywords: "wink kedip", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😊", noto_code: "1f60a", keywords: "blush warm happy malu senyum", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😇", noto_code: "1f607", keywords: "innocent angel halo baik", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🥰", noto_code: "1f970", keywords: "love hearts adore sayang cinta", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😍", noto_code: "1f60d", keywords: "heart eyes love suka cinta", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤩", noto_code: "1f929", keywords: "star struck wow keren kagum", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😘", noto_code: "1f618", keywords: "kiss heart cium", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😋", noto_code: "1f60b", keywords: "yum delicious enak", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😛", noto_code: "1f61b", keywords: "tongue playful", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😜", noto_code: "1f61c", keywords: "wink tongue crazy", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤪", noto_code: "1f92a", keywords: "zany goofy kocak", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😝", noto_code: "1f61d", keywords: "squinting tongue", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤑", noto_code: "1f911", keywords: "money rich cuan duit", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤗", noto_code: "1f917", keywords: "hug peluk", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤭", noto_code: "1f92d", keywords: "giggle oops hehe", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤫", noto_code: "1f92b", keywords: "shush quiet diem", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤔", noto_code: "1f914", keywords: "thinking hmm mikir", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🫡", noto_code: "1fae1", keywords: "salute hormat respect", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤐", noto_code: "1f910", keywords: "zipper mouth secret", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤨", noto_code: "1f928", keywords: "raised eyebrow sus curiga", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😐", noto_code: "1f610", keywords: "neutral flat datar", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😑", noto_code: "1f611", keywords: "expressionless bruh", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😶", noto_code: "1f636", keywords: "speechless no mouth", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😏", noto_code: "1f60f", keywords: "smirk smug", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😒", noto_code: "1f612", keywords: "unamused side eye", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🙄", noto_code: "1f644", keywords: "eye roll malas", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😬", noto_code: "1f62c", keywords: "grimace awkward yikes", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😮‍💨", noto_code: "1f62e_200d_1f4a8", keywords: "exhale sigh lega", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😌", noto_code: "1f60c", keywords: "relieved calm tenang", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😔", noto_code: "1f614", keywords: "pensive sad sedih", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😴", noto_code: "1f634", keywords: "sleeping zzz tidur ngantuk", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤤", noto_code: "1f924", keywords: "drooling ngiler", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😷", noto_code: "1f637", keywords: "mask sick sakit", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤒", noto_code: "1f912", keywords: "thermometer sick fever demam", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤢", noto_code: "1f922", keywords: "nauseated sick mual", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤮", noto_code: "1f92e", keywords: "vomiting muntah", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🥵", noto_code: "1f975", keywords: "hot heat panas", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🥶", noto_code: "1f976", keywords: "cold freezing dingin", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😵", noto_code: "1f635", keywords: "dizzy pusing", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤯", noto_code: "1f92f", keywords: "mind blown exploding kaget gila", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤠", noto_code: "1f920", keywords: "cowboy hat", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🥳", noto_code: "1f973", keywords: "party celebrate selamat", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😎", noto_code: "1f60e", keywords: "cool sunglasses keren santai", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤓", noto_code: "1f913", keywords: "nerd glasses pintar", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🧐", noto_code: "1f9d0", keywords: "monocle inspect curiga", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😕", noto_code: "1f615", keywords: "confused bingung", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😟", noto_code: "1f61f", keywords: "worried khawatir", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😮", noto_code: "1f62e", keywords: "open mouth wow kaget", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😯", noto_code: "1f62f", keywords: "hushed surprised", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😲", noto_code: "1f632", keywords: "astonished shocked kaget", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😳", noto_code: "1f633", keywords: "flushed blush kaget malu", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🥺", noto_code: "1f97a", keywords: "pleading puppy eyes mohon", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🥹", noto_code: "1f979", keywords: "holding back tears terharu", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😢", noto_code: "1f622", keywords: "cry sad tear sedih nangis", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😭", noto_code: "1f62d", keywords: "sob crying loud nangis sedih", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😱", noto_code: "1f631", keywords: "scream fear takut kaget", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😤", noto_code: "1f624", keywords: "triumph huff kesal", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😡", noto_code: "1f621", keywords: "angry rage mad marah", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤬", noto_code: "1f92c", keywords: "swearing cursing marah", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "😈", noto_code: "1f608", keywords: "devil smiling evil", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "💀", noto_code: "1f480", keywords: "skull dead rip tengkorak ngakak", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤡", noto_code: "1f921", keywords: "clown badut", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "👻", noto_code: "1f47b", keywords: "ghost boo hantu", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "👽", noto_code: "1f47d", keywords: "alien ufo", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🤖", noto_code: "1f916", keywords: "robot bot ai", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "💩", noto_code: "1f4a9", keywords: "poop", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🙈", noto_code: "1f648", keywords: "see no evil monkey malu", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🙉", noto_code: "1f649", keywords: "hear no evil monkey", group: StandardEmojiGroup::Smileys },
    StandardEmoji { ch: "🙊", noto_code: "1f64a", keywords: "speak no evil monkey", group: StandardEmojiGroup::Smileys },

    // Gestures & Hands
    StandardEmoji { ch: "👍", noto_code: "1f44d", keywords: "thumbs up like yes ok mantap jempol", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "👎", noto_code: "1f44e", keywords: "thumbs down dislike no", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "👏", noto_code: "1f44f", keywords: "clap applause bravo tepuk tangan", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "🙌", noto_code: "1f64c", keywords: "raised hands hooray mantap", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "🙏", noto_code: "1f64f", keywords: "pray please thanks makasih amin tolong", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "🤝", noto_code: "1f91d", keywords: "handshake deal setuju", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "🫶", noto_code: "1faf6", keywords: "heart hands love", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "👋", noto_code: "1f44b", keywords: "wave hello hi bye halo dadah", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "👌", noto_code: "1f44c", keywords: "ok nice mantap sip", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "✌️", noto_code: "270c", keywords: "peace victory damai", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "🤞", noto_code: "1f91e", keywords: "crossed fingers luck semoga", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "🤟", noto_code: "1f91f", keywords: "love you rock", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "🤘", noto_code: "1f918", keywords: "rock metal horns", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "🤙", noto_code: "1f919", keywords: "call me shaka santuy", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "💪", noto_code: "1f4aa", keywords: "muscle strong flex kuat semangat", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "👊", noto_code: "1f44a", keywords: "fist bump bro", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "✊", noto_code: "270a", keywords: "raised fist semangat", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "🫵", noto_code: "1faf5", keywords: "pointing you kamu", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "👆", noto_code: "1f446", keywords: "point up atas", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "👇", noto_code: "1f447", keywords: "point down bawah", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "👀", noto_code: "1f440", keywords: "eyes look watch lihat", group: StandardEmojiGroup::Gestures },
    StandardEmoji { ch: "🧠", noto_code: "1f9e0", keywords: "brain smart big brain otak", group: StandardEmojiGroup::Gestures },

    // Hearts & Reactions
    StandardEmoji { ch: "❤️", noto_code: "2764", keywords: "red heart love hati cinta", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "🧡", noto_code: "1f9e1", keywords: "orange heart", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "💛", noto_code: "1f49b", keywords: "yellow heart", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "💚", noto_code: "1f49a", keywords: "green heart", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "💙", noto_code: "1f499", keywords: "blue heart", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "💜", noto_code: "1f49c", keywords: "purple heart", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "🖤", noto_code: "1f5a4", keywords: "black heart", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "🤍", noto_code: "1f90d", keywords: "white heart", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "💔", noto_code: "1f494", keywords: "broken heart patah hati", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "❤️‍🔥", noto_code: "2764_200d_1f525", keywords: "heart on fire passion", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "💕", noto_code: "1f495", keywords: "two hearts love", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "💖", noto_code: "1f496", keywords: "sparkling heart", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "🔥", noto_code: "1f525", keywords: "fire lit hot api keren gacor", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "✨", noto_code: "2728", keywords: "sparkles shiny magic bintang", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "⭐", noto_code: "2b50", keywords: "star bintang", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "🌟", noto_code: "1f31f", keywords: "glowing star", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "💯", noto_code: "1f4af", keywords: "100 hundred perfect setuju", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "💥", noto_code: "1f4a5", keywords: "boom explosion", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "⚡", noto_code: "26a1", keywords: "lightning zap fast petir", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "🎉", noto_code: "1f389", keywords: "party popper tada selamat", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "🎊", noto_code: "1f38a", keywords: "confetti ball", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "👑", noto_code: "1f451", keywords: "crown king queen raja", group: StandardEmojiGroup::Hearts },
    StandardEmoji { ch: "💎", noto_code: "1f48e", keywords: "gem diamond berlian", group: StandardEmojiGroup::Hearts },

    // Animals & Nature
    StandardEmoji { ch: "🐱", noto_code: "1f431", keywords: "cat kucing meow", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🐶", noto_code: "1f436", keywords: "dog anjing", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🦊", noto_code: "1f98a", keywords: "fox rubah", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🐻", noto_code: "1f43b", keywords: "bear beruang", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🐼", noto_code: "1f43c", keywords: "panda", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🐸", noto_code: "1f438", keywords: "frog pepe kodok", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🐵", noto_code: "1f435", keywords: "monkey monyet", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🦁", noto_code: "1f981", keywords: "lion singa", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🐧", noto_code: "1f427", keywords: "penguin", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🦅", noto_code: "1f985", keywords: "eagle elang", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🐐", noto_code: "1f410", keywords: "goat greatest kambing", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🦈", noto_code: "1f988", keywords: "shark hiu", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🦋", noto_code: "1f98b", keywords: "butterfly kupu", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🌸", noto_code: "1f338", keywords: "cherry blossom sakura bunga", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🌹", noto_code: "1f339", keywords: "rose mawar", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🌻", noto_code: "1f33b", keywords: "sunflower", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🌳", noto_code: "1f333", keywords: "tree pohon", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🌈", noto_code: "1f308", keywords: "rainbow pelangi", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "☀️", noto_code: "2600", keywords: "sun matahari", group: StandardEmojiGroup::Animals },
    StandardEmoji { ch: "🌙", noto_code: "1f319", keywords: "moon malam bulan", group: StandardEmojiGroup::Animals },

    // Food & Drink
    StandardEmoji { ch: "☕", noto_code: "2615", keywords: "coffee tea kopi teh", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🧋", noto_code: "1f9cb", keywords: "boba bubble tea", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍕", noto_code: "1f355", keywords: "pizza", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍔", noto_code: "1f354", keywords: "burger", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍟", noto_code: "1f35f", keywords: "fries kentang", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍜", noto_code: "1f35c", keywords: "ramen noodles mie", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍣", noto_code: "1f363", keywords: "sushi", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍿", noto_code: "1f37f", keywords: "popcorn nonton drama", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🎂", noto_code: "1f382", keywords: "birthday cake kue ultah", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍩", noto_code: "1f369", keywords: "donut donat", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍪", noto_code: "1f36a", keywords: "cookie kue", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍦", noto_code: "1f366", keywords: "ice cream es krim", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍓", noto_code: "1f353", keywords: "strawberry stroberi", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍉", noto_code: "1f349", keywords: "watermelon semangka", group: StandardEmojiGroup::Food },
    StandardEmoji { ch: "🍻", noto_code: "1f37b", keywords: "cheers drinks", group: StandardEmojiGroup::Food },

    // Activities & Gaming
    StandardEmoji { ch: "🎮", noto_code: "1f3ae", keywords: "gaming controller game main", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🏆", noto_code: "1f3c6", keywords: "trophy win juara piala", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🥇", noto_code: "1f947", keywords: "first gold medal juara 1", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🎯", noto_code: "1f3af", keywords: "target bullseye tepat", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🎲", noto_code: "1f3b2", keywords: "dice dadu gacha", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🎵", noto_code: "1f3b5", keywords: "music note musik lagu", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🎶", noto_code: "1f3b6", keywords: "music notes lagu", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🎸", noto_code: "1f3b8", keywords: "guitar gitar", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🎧", noto_code: "1f3a7", keywords: "headphones audio", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🎤", noto_code: "1f3a4", keywords: "microphone mic nyanyi", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🎬", noto_code: "1f3ac", keywords: "clapper movie video film", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "⚽", noto_code: "26bd", keywords: "soccer football bola", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🏀", noto_code: "1f3c0", keywords: "basketball basket", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🚀", noto_code: "1f680", keywords: "rocket launch moon roket gas", group: StandardEmojiGroup::Activities },
    StandardEmoji { ch: "🎁", noto_code: "1f381", keywords: "gift present hadiah", group: StandardEmojiGroup::Activities },

    // Objects & Symbols
    StandardEmoji { ch: "💡", noto_code: "1f4a1", keywords: "idea light bulb ide", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "💻", noto_code: "1f4bb", keywords: "laptop computer pc coding", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "📱", noto_code: "1f4f1", keywords: "phone mobile hp", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "📷", noto_code: "1f4f7", keywords: "camera foto", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "🔔", noto_code: "1f514", keywords: "bell notify lonceng", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "📌", noto_code: "1f4cc", keywords: "pin pinned", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "💬", noto_code: "1f4ac", keywords: "chat speech comment", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "📢", noto_code: "1f4e2", keywords: "loudspeaker announce", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "✅", noto_code: "2705", keywords: "check yes done benar", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "❌", noto_code: "274c", keywords: "cross no wrong salah", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "⚠️", noto_code: "26a0", keywords: "warning alert", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "❓", noto_code: "2753", keywords: "question tanya", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "❗", noto_code: "2757", keywords: "exclamation penting", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "♻️", noto_code: "267b", keywords: "recycle", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "🇮🇩", noto_code: "1f1ee_1f1e9", keywords: "indonesia id flag bendera", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "🇯🇵", noto_code: "1f1ef_1f1f5", keywords: "japan jp flag jepang", group: StandardEmojiGroup::Symbols },
    StandardEmoji { ch: "🇺🇸", noto_code: "1f1fa_1f1f8", keywords: "usa us flag", group: StandardEmojiGroup::Symbols },
];

pub(crate) enum EmojiPick {
    Custom {
        orig_idx: usize,
        shortcut: String,
        has_url: bool,
    },
    Unicode(&'static str),
}

/// Paints a Noto Color Emoji PNG when loaded, falling back immediately to the native Unicode glyph.
pub(crate) fn paint_standard_emoji(ui: &mut egui::Ui, rect: Rect, em: &StandardEmoji) {
    let url = noto_emoji_url(em.noto_code);
    let img = egui::Image::new(url.as_str())
        .show_loading_spinner(false)
        .fit_to_exact_size(rect.size());
    let loaded = matches!(
        img.load_for_size(ui.ctx(), rect.size()),
        Ok(egui::load::TexturePoll::Ready { .. })
    );
    if loaded {
        img.paint_at(ui, rect);
    } else {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            em.ch,
            theme::regular((rect.height() * 0.82).max(14.0)),
            Color32::WHITE,
        );
    }
}

/// Shared categorized emoji picker used by Live Chat, Video Comments, and Replies.
/// Tabs: 0 = All, 1 = Channel, 2 = YouTube, 3 = Emoji (Standard Unicode).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_emoji_picker_panel(
    ui: &mut egui::Ui,
    id_salt: &str,
    emotes: &[LiveChatEmote],
    active_tab: &mut u8,
    search: &mut String,
    max_height: f32,
) -> Option<EmojiPick> {
    let has_ch = emotes
        .iter()
        .any(|e| e.category == LiveChatEmoteCategory::Channel);
    let has_yt = emotes
        .iter()
        .any(|e| e.category == LiveChatEmoteCategory::YouTube);

    // If the currently selected tab is unavailable (e.g. switched to a channel without custom emotes), fall back to All.
    if (*active_tab == 1 && !has_ch) || (*active_tab == 2 && !has_yt) {
        *active_tab = 0;
    }

    let mut picked: Option<EmojiPick> = None;

    Frame::new()
        .fill(Color32::from_rgb(22, 22, 26))
        .stroke(Stroke::new(1.0, Color32::from_white_alpha(24)))
        .corner_radius(10)
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Row 1: Full-width rounded search pill (never clipped to "Searc...")
            let search_h = 26.0;
            let search_w = ui.available_width();
            let (srect, sresp) = ui.allocate_exact_size(vec2(search_w, search_h), Sense::click());
            ui.painter()
                .rect_filled(srect, search_h * 0.5, Color32::from_rgb(16, 16, 20));
            ui.painter().rect_stroke(
                srect,
                search_h * 0.5,
                Stroke::new(1.0, Color32::from_white_alpha(24)),
                egui::StrokeKind::Inside,
            );
            theme::draw_icon_centered(
                ui.painter(),
                pos2(srect.left() + 13.0, srect.center().y),
                icon::SEARCH,
                11.5,
                theme::text_dim(),
            );
            let clearable = !search.is_empty();
            let inner = Rect::from_min_max(
                pos2(srect.left() + 26.0, srect.center().y - 9.0),
                pos2(
                    srect.right() - if clearable { 24.0 } else { 10.0 },
                    srect.center().y + 9.0,
                ),
            );
            let mut input_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let edit = input_ui.add_sized(
                inner.size(),
                egui::TextEdit::singleline(search)
                    .hint_text(
                        RichText::new(crate::i18n::t("emoji.search_placeholder"))
                            .font(theme::regular(11.5))
                            .color(theme::text_faint()),
                    )
                    .font(theme::regular(11.5))
                    .frame(Frame::NONE)
                    .align(Align2::LEFT_CENTER)
                    .desired_width(inner.width()),
            );
            if clearable {
                let x_rect = Rect::from_center_size(
                    pos2(srect.right() - 13.0, srect.center().y),
                    vec2(18.0, 18.0),
                );
                let x_resp = ui
                    .interact(
                        x_rect,
                        ui.make_persistent_id((id_salt, "emoji_search_clear")),
                        Sense::click(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                if x_resp.hovered() {
                    ui.painter().circle_filled(
                        x_rect.center(),
                        8.5,
                        Color32::from_white_alpha(22),
                    );
                }
                theme::draw_icon_centered(
                    ui.painter(),
                    x_rect.center(),
                    icon::X,
                    11.0,
                    theme::text_dim(),
                );
                if x_resp.clicked() {
                    search.clear();
                    edit.request_focus();
                }
            }
            if sresp.clicked() {
                edit.request_focus();
            }

            ui.add_space(6.0);

            // Row 2: Uniformly aligned category pill tabs
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 24.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.spacing_mut().button_padding = vec2(9.0, 2.0);
                    let tabs: &[(u8, &str, bool)] = &[
                        (0, crate::i18n::t("emoji.tab_all"), true),
                        (1, crate::i18n::t("emoji.tab_channel"), has_ch),
                        (2, crate::i18n::t("emoji.tab_youtube"), has_yt),
                        (3, crate::i18n::t("emoji.tab_emoji"), true),
                    ];
                    for &(id, lbl, show) in tabs {
                        if !show {
                            continue;
                        }
                        let active = *active_tab == id;
                        let b = egui::Button::new(
                            RichText::new(lbl)
                                .font(if active {
                                    theme::semibold(11.0)
                                } else {
                                    theme::medium(11.0)
                                })
                                .color(if active {
                                    Color32::from_rgb(15, 15, 15)
                                } else {
                                    theme::text_dim()
                                }),
                        )
                        .fill(if active {
                            Color32::from_rgb(241, 241, 241)
                        } else {
                            theme::chip()
                        })
                        .corner_radius(12)
                        .min_size(vec2(0.0, 24.0));
                        if ui
                            .add(b)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            *active_tab = id;
                        }
                    }
                },
            );
            ui.add_space(6.0);

            let q_low = search.trim().to_ascii_lowercase();
            let show_ch = (*active_tab == 0 || *active_tab == 1) && has_ch;
            let show_yt = (*active_tab == 0 || *active_tab == 2) && has_yt;
            let show_std = *active_tab == 0 || *active_tab == 3;

            let matches_emote = |em: &LiveChatEmote| -> bool {
                q_low.is_empty()
                    || em.shortcut.to_ascii_lowercase().contains(&q_low)
                    || em.emoji_id.to_ascii_lowercase().contains(&q_low)
                    || em
                        .search_terms
                        .iter()
                        .any(|t| t.to_ascii_lowercase().contains(&q_low))
            };

            let ch_list: Vec<(usize, &LiveChatEmote)> = if show_ch {
                emotes
                    .iter()
                    .enumerate()
                    .filter(|(_, em)| {
                        em.category == LiveChatEmoteCategory::Channel && matches_emote(em)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let yt_list: Vec<(usize, &LiveChatEmote)> = if show_yt {
                emotes
                    .iter()
                    .enumerate()
                    .filter(|(_, em)| {
                        em.category == LiveChatEmoteCategory::YouTube && matches_emote(em)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let std_remote: Vec<(usize, &LiveChatEmote)> = if show_std {
                emotes
                    .iter()
                    .enumerate()
                    .filter(|(_, em)| {
                        em.category == LiveChatEmoteCategory::Standard && matches_emote(em)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let std_builtin: Vec<&StandardEmoji> = if show_std {
                STANDARD_EMOJIS
                    .iter()
                    .filter(|em| {
                        q_low.is_empty()
                            || em.ch.contains(&q_low)
                            || em.keywords.contains(&q_low)
                            || em.group.label().to_ascii_lowercase().contains(&q_low)
                    })
                    .collect()
            } else {
                Vec::new()
            };

            let draw_custom_grid = |ui: &mut egui::Ui,
                                    items: &[(usize, &LiveChatEmote)],
                                    picked: &mut Option<EmojiPick>| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    for &(orig_idx, em) in items.iter().take(240) {
                        let (erect, eresp) = ui.allocate_exact_size(
                            vec2(28.0, 28.0),
                            if em.is_locked {
                                Sense::hover()
                            } else {
                                Sense::click()
                            },
                        );
                        if !ui.is_rect_visible(erect) {
                            continue;
                        }
                        if !em.is_locked && eresp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(erect, 6.0, theme::chip_hover());
                        }
                        if let Some(u) = &em.url {
                            let mut img = egui::Image::new(u)
                                .show_loading_spinner(false)
                                .fit_to_exact_size(vec2(23.0, 23.0));
                            if em.is_locked {
                                img = img.tint(Color32::from_white_alpha(95));
                            }
                            img.paint_at(ui, erect.shrink(2.5));
                        } else {
                            ui.painter().text(
                                erect.center(),
                                Align2::CENTER_CENTER,
                                &em.shortcut,
                                theme::regular(10.5),
                                if em.is_locked {
                                    theme::text_faint()
                                } else {
                                    theme::text()
                                },
                            );
                        }
                        let tip = if em.is_locked {
                            crate::i18n::tf(
                                "emoji.members_only_tip",
                                &[("shortcut", &em.shortcut)],
                            )
                        } else {
                            em.shortcut.clone()
                        };
                        if eresp.on_hover_text(tip).clicked() && !em.is_locked {
                            *picked = Some(EmojiPick::Custom {
                                orig_idx,
                                shortcut: em.shortcut.clone(),
                                has_url: em.url.is_some(),
                            });
                        }
                    }
                });
            };

            let section_hdr = |ui: &mut egui::Ui, title: &str| {
                ui.label(
                    RichText::new(title)
                        .font(theme::semibold(10.0))
                        .color(theme::text_faint()),
                );
                ui.add_space(3.0);
            };

            ScrollArea::vertical()
                .id_salt(id_salt)
                .max_height(max_height)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let total_any = !ch_list.is_empty()
                        || !yt_list.is_empty()
                        || !std_remote.is_empty()
                        || !std_builtin.is_empty();
                    if !total_any {
                        ui.label(
                            RichText::new(crate::i18n::t("emoji.no_matching"))
                                .font(theme::regular(11.5))
                                .color(theme::text_dim()),
                        );
                        return;
                    }

                    let show_headers = *active_tab == 0 || *active_tab == 3;
                    if !ch_list.is_empty() {
                        if show_headers {
                            section_hdr(ui, crate::i18n::t("emoji.hdr_channel"));
                        }
                        draw_custom_grid(ui, &ch_list, &mut picked);
                        ui.add_space(6.0);
                    }
                    if !yt_list.is_empty() {
                        if show_headers {
                            section_hdr(ui, crate::i18n::t("emoji.hdr_youtube"));
                        }
                        draw_custom_grid(ui, &yt_list, &mut picked);
                        ui.add_space(6.0);
                    }
                    if !std_remote.is_empty() {
                        if show_headers {
                            section_hdr(ui, crate::i18n::t("emoji.hdr_standard"));
                        }
                        draw_custom_grid(ui, &std_remote, &mut picked);
                        ui.add_space(6.0);
                    }
                    if !std_builtin.is_empty() {
                        if q_low.is_empty() {
                            for grp in StandardEmojiGroup::ALL {
                                let grp_items: Vec<&StandardEmoji> = std_builtin
                                    .iter()
                                    .copied()
                                    .filter(|e| e.group == grp)
                                    .collect();
                                if grp_items.is_empty() {
                                    continue;
                                }
                                section_hdr(ui, &grp.label().to_uppercase());
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                    for em in grp_items {
                                        let (erect, eresp) = ui.allocate_exact_size(
                                            vec2(28.0, 28.0),
                                            Sense::click(),
                                        );
                                        if !ui.is_rect_visible(erect) {
                                            continue;
                                        }
                                        if eresp.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            ui.painter().rect_filled(
                                                erect,
                                                6.0,
                                                theme::chip_hover(),
                                            );
                                        }
                                        paint_standard_emoji(ui, erect.shrink(3.0), em);
                                        let tip = em
                                            .keywords
                                            .split_whitespace()
                                            .next()
                                            .unwrap_or(em.ch);
                                        if eresp
                                            .on_hover_text(format!("{}  :{tip}:", em.ch))
                                            .clicked()
                                        {
                                            picked = Some(EmojiPick::Unicode(em.ch));
                                        }
                                    }
                                });
                                ui.add_space(6.0);
                            }
                        } else {
                            if show_headers {
                                section_hdr(ui, crate::i18n::t("emoji.hdr_emoji"));
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                for em in std_builtin {
                                    let (erect, eresp) =
                                        ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                                    if !ui.is_rect_visible(erect) {
                                        continue;
                                    }
                                    if eresp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        ui.painter().rect_filled(erect, 6.0, theme::chip_hover());
                                    }
                                    paint_standard_emoji(ui, erect.shrink(3.0), em);
                                    let tip = em
                                        .keywords
                                        .split_whitespace()
                                        .next()
                                        .unwrap_or(em.ch);
                                    if eresp
                                        .on_hover_text(format!("{}  :{tip}:", em.ch))
                                        .clicked()
                                    {
                                        picked = Some(EmojiPick::Unicode(em.ch));
                                    }
                                }
                            });
                        }
                    }
                });
        });

    picked
}
