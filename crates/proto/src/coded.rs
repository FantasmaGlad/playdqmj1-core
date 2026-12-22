macro_rules! coded_enum {
    ($name:ident: $repr:ident, $as_raw:ident, $error:ident { $($variant:ident = $code:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr($repr)]
        pub enum $name {
            $($variant = $code),+
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub const fn from_raw(raw: $repr) -> Result<Self, ProtoError> {
                match raw {
                    $($code => Ok(Self::$variant),)+
                    _ => Err(ProtoError::$error(raw)),
                }
            }

            pub const fn $as_raw(self) -> $repr {
                self as $repr
            }
        }
    };
}

pub(crate) use coded_enum;
