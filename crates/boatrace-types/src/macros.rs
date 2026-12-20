/// 番号と名前を持つ enum を作る。
///
/// 1行が `値 = 番号 => "名前"` か `値 = 番号 => ("名前", "短い名前")` で、短い名前はすべての値に
/// 付けるか、どれにも付けない。番号は PHP 版の enum の値と同じにする。
macro_rules! enumeration {
    (
        $(#[$attr:meta])*
        pub enum $enum:ident {
            $($variant:ident = $number:literal => ($name:literal, $short_name:literal)),+ $(,)?
        }
    ) => {
        enumeration! {
            $(#[$attr])*
            pub enum $enum {
                $($variant = $number => $name),+
            }
        }

        impl $enum {
            /// 短い名前。
            #[must_use]
            pub const fn short_name(self) -> &'static str {
                match self {
                    $(Self::$variant => $short_name,)+
                }
            }

            /// 短い名前から引く。知らない名前なら `None`。
            #[must_use]
            pub fn from_short_name(short_name: &str) -> Option<Self> {
                match short_name {
                    $($short_name => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
    (
        $(#[$attr:meta])*
        pub enum $enum:ident {
            $($variant:ident = $number:literal => $name:literal),+ $(,)?
        }
    ) => {
        $(#[$attr])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum $enum {
            $(
                #[doc = concat!("`", $name, "`（番号 ", stringify!($number), "）")]
                $variant = $number,
            )+
        }

        impl $enum {
            /// すべての値。番号の順に並ぶ。
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// 番号。サイトと DB で使う値。
            #[must_use]
            pub const fn number(self) -> u8 {
                self as u8
            }

            /// 番号から引く。知らない番号なら `None`。
            #[must_use]
            pub const fn from_number(number: u8) -> Option<Self> {
                match number {
                    $($number => Some(Self::$variant),)+
                    _ => None,
                }
            }

            /// 名前。
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)+
                }
            }

            /// 名前から引く。知らない名前なら `None`。
            #[must_use]
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}
