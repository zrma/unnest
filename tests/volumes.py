"""rars 0.13.6으로 만든 RAR 4와 헤더 암호화 RAR 5 분할 샘플."""
import base64

RAR_PARTS = {
    "new.part01.rar": base64.b64decode(
        "UmFyIRoHAQDblCS+IQQAAAEP9Ba0HnwYjdeLwhnL8MqzQU/fX83Nx7bcPofO1iorL7s+3ZDhWO3g1oc8"
        "Y3hDK/bBllSkhVHhDJHD0iE6cGc6Z3fFx8Z2ekZCGkjgTS4HrL/y6FIXYlkLcRuydgQZsjFXoaWumMKw"
        "ehaunhK6cmFycy8wLjEzLjYKbWFya2VyLXNjaGVtYT0xCuzneivLecHqJkdPsq5RHj3BwCCZdwjxy285"
        "kRsF6LI0AjkLsSwjmJP/w3Jbaw3bbT6f51/QOFDQlMJHWlkbyPC5Ra3orQeOlA3Fetbw1Zyvt/Co8PES"
        "sW++rov3RusSJaMf8KzIhrjVvP1/JgTm7zFA+TfKEcUPskIBn1Rz+g0mJSi1Gpnqdj/3hu434u+qY3dF"
        "3OPVV5ZokCNDlS/6WufC1bUna01JtbQNsrVJBNtSpwHe4a9IRlSTL5z1T5Q6UwBHYO9TySb9Wvm1YT0F"
        "h6+oNmW5tm1o7vawuOUcAn+uoKlM2BAKXjTvOEOOXc7ArouRzkmpiN3cs2gGnAm9nLyfLh/9vsG5Z5ss"
        "BSlaPJT/+tsg01xs79XL9UL5os4jQNJJtl47VwLhDL1IN24iJx6O7LQRvSMlFh+LlHa4qMpqRtM7FG+t"
        "XFQP2QaIq2oqsjUcl0vP22oz69LomcxsZs6hjZl8BRI="
    ),
    "new.part02.rar": base64.b64decode(
        "UmFyIRoHAQDblCS+IQQAAAEP9Ba0HnwYjdeLwhnL8MqzQU/fX83Nx7bcPofO1gP4lED6yD0paHTTGHyc"
        "0bgtjLGwoc1miS1b242BqbKB+OAL+62U8E0Ydicpmwz2LZrXcQkYwBpP6zlqW2+j2IAvOPQwKemdyw02"
        "mwsd8I3gEgDNi3553fxCz2klKVfEvZQvLBzwszsoCHDO9ApA34mp+xNkE/TxgRiMTKX/zE4PoVwzOM13"
        "0Zch6Jgp7HIhpShVFJRwERh4r3mdbaI1/8B6f+GDv1U0GhI6vMiKAUPeJqbhcVzvBUsmssG/YrDcQC5W"
        "OVQjPqhNNCh6CoHxEFtmveX/AAJV2rZhNrWCFZLNJu70xmatD6ihCzfYPCPr9G0wzqbC7yI/L4USq4+c"
        "/RpB0x7hM4j8ILgk82Sj8JrCzDm6G6jmmGFNMCcbD5wgLL1e2b9/+ITssmuvLBmKMoBu5TUnRMeq0IdH"
        "24CEKAHgcGyeButRDba/tRNTmi1903SoUpWqC8uoyoyZMcgTidIiRk0Wb7b2IMYb5cglXgek2SUaPvru"
        "EN4AM6yir5u4aPnkI2RWHnTd8cKPLiCFg5zg3OPsD49yYXJzLzAuMTMuNgptYXJrZXItc2NoZW1hPTEK"
        "nBhEnGxy/VzHUdah2iwhTBmpXYTUnQwKDCWSEYzzBss="
    ),
    "new.part03.rar": base64.b64decode(
        "UmFyIRoHAQDblCS+IQQAAAEP9Ba0HnwYjdeLwhnL8MqzQU/fX83Nx7bcPofO1mvSRXoQHuqNQaWLP4Ca"
        "k6QX5ywFaUYdKG7/NPpDBkx2Gy/BKhL7DqCcsDiwdh6UQOB3BIVo1FOJqWlnEo7wIFfKwHpp/H/m8/eK"
        "4/cKKcMuvr/uv5XShy75+KTTYer19jYftVRLf2hPvza2uQCptLaZ+wA695uUOeks+lWKhWf7OLVjEaPC"
        "lMCGymMoZAVbtAFnrYg+8ABAmBo8pEOIgXLrgLSPk3eX13o/fL6iGq6hmMpXYParVyQZJkn1AcVaFeU/"
        "q+9FBH0rZsCc120XfzQL8byhbwiQ6ZDUNZWXv5K39mKiBUHn5ogsVYv2aEcFXK7Stw05SGyhWBCUKuL8"
        "cGhKKarHQ4AXZb4wFycpemYLW0Zt1E4ERZQvFGEMs7VLSeSGHL81tELnq6jCdhCYjtXUsVcCwxxAMemt"
        "/jPSeWm2Y02Gd0xd6cQ+Z6CL561LVBQl4GkXHKKQSOan2qTra02ImUyMDbs7YspGIwlsHsaxjAVSbiIY"
        "/3zVLbkxMRH0YRnDD8KFhhJEyLY2areUTeCaOY/7ygNyYXJzLzAuMTMuNgptYXJrZXItc2NoZW1hPTEK"
        "xIbXKY0aornU1jJ1lWgTa6M4HHUFcrtb56zJSyI115M="
    ),
    "new.part04.rar": base64.b64decode(
        "UmFyIRoHAQDblCS+IQQAAAEP9Ba0HnwYjdeLwhnL8MqzQU/fX83Nx7bcPofO1mcG3ETJobZxAT3JDDrr"
        "CNg2z1Bte3PIEwW7fH310s90Frnyuk8GjceDw/u4yQndUhkYwAY2unhLIRJohmxiShXPOWgch3KwoEGu"
        "PjB5ek2pQ0Ly+hDYMN0UlU/O304gc1OP/4JPlT3sTplJHBdy+kaukFlvaGBJpwyjWIfElFTSTaTh/RUy"
        "DFAw/daZ6ZY+o8bkhFFdjNZX4C8lCKyNdquhUBbnHY2Dea6KKauYkKTlmGiof6f0aEm0+aimP/HAmLhY"
        "TmGtGgpzB9E0YFMeeUt6K1XOg6lhfSw8ewJUAMw3IFYl6qm+t9tHVrAgnqy9P/jBWGlixNSNtG4YMwl5"
        "Q+s/rM6wUBokRBpULUArHoC8wyDv9Fnzdd77hrX8Of9VEbfeutW1oCbk+CNQ0P664aq01ruxliN+V7od"
        "COpY9yMil2yKE6bvTgvc3km+ReCwAQQ+9PzXVKc2a/bRrIXIfpHqxgTA91KEGCATgbQB5AgYAQTLeDAw"
        "JCa8txD04ZeXE/rSCZhKZuh4Va7RKWoBW+NNVR/P3xhyYXJzLzAuMTMuNgptYXJrZXItc2NoZW1hPTEK"
        "MvUyqz5/yd4zhwSH9Ejl/e62sprMeu3pX3e118Bom/w="
    ),
    "new.part05.rar": base64.b64decode(
        "UmFyIRoHAQDblCS+IQQAAAEP9Ba0HnwYjdeLwhnL8MqzQU/fX83Nx7bcPofO1ro2ZL2/Mg65TYevPBzo"
        "XLCz7cRrcLsi0UyW4jyyZrh5USihzEDEYehLPjv5FhepoFAnKHqRA+FckPeOa9PRFzgwrhGeh48IAk2U"
        "KiVwBwOCvrQTHQyWYEXuJDPKpW73V7zRT76k63LNTZdVAAX0drn3gS/vd7XPXe2hC9clMAkV3dTwqN8f"
        "sorf31Klda1eNLSu8LfrCTqb4Vi6KUvBJ2UZXb2xVZgIH4phUcyU/k0G5pfAXqPzeCCZvFRB46KOgpfY"
        "co8hsFiYaNK2X/pJL5nht8jtN5feD+gknzupTHvXCm0MSe66wV1BdL1LosQBFW3FoFsV/O8Ct7b2DbLU"
        "tiMttovCqxImMc102H/9P0CcRTtTt57ya69oHFEiu/x6bFwmozNSLBm9FzPKWZ7a1qZSdTyUnRJ+uk+4"
        "3FLxU9DYTdzYt51oTBtEym5+3JVneh0T9OgTgih5rB6XptzuqcybXvalcKOaNGgP/fByMmFyXckFgQTa"
        "pvm/o6bt7hWpHcX97tj6Q/DDU8uvJA3IHHUuGHjOzRtyYXJzLzAuMTMuNgptYXJrZXItc2NoZW1hPTEK"
        "kIZe8ufRuC0ooF4mVlTnIDjDUp9eGciiI/TbIVXdCMk="
    ),
    "new.part06.rar": base64.b64decode(
        "UmFyIRoHAQDblCS+IQQAAAEP9Ba0HnwYjdeLwhnL8MqzQU/fX83Nx7bcPofO1rAAVksj1m1MLgry9FaE"
        "wbGKedWQvKIec96LXUg/xpK8gL+JFvNkDx9DpSDHPGjb9VSndUwHYNtBDRGrM1j/sePsRBHBbtjeqrUw"
        "P5hs/bNYEaP1EBHFmL49V5FHphKjIxSi1t0asbbjPh/wotBTyv3xTQcVl8z0UpqIqLVK/uwoLc5y5dwP"
        "LykvVNnroJ0tZkBo6Boum/wmJHadcaWtHfqvCHDc054XPpJ+CGc7OdXjzAZyYXJzLzAuMTMuNgptYXJr"
        "ZXItc2NoZW1hPTEK4Ih8CixbwX7Vsyp9+kOlSaEuIc5F8NC/bRABHg23DPk="
    ),
    "old.r00": base64.b64decode(
        "UmFyIRoHAPH7cwEADQAAAAAAAAB/hXQjgDIAZgEAAMADAAAAOdGG4gAAAAAdMBIAIAAAAFRvcC9Ub3Av"
        "7ZWc6riALnR4dGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxl"
        "c2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxl"
        "c2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxl"
        "c2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxl"
        "c2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxl"
        "c2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxlc2FtcGxl"
        "c2FtcGxlc2HAdXoAwCQAHAAAABwAAAAAwO08jQAAAAAdMAQAAAAAAFJBUlNyYXJzLzAuMTMuNgptYXJr"
        "ZXItc2NoZW1hPTEKeU97D0AUAL1CSk0BAAAAAAAAAAA="
    ),
    "old.r01": base64.b64decode(
        "UmFyIRoHAPH7cwEADQAAAAAAAAClHXQhgDIA9AAAAMADAAAACb0IUgAAAAAdMBIAIAAAAFRvcC9Ub3Av"
        "7ZWc6riALnR4dG1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1w"
        "bGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1w"
        "bGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1w"
        "bGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1w"
        "bGVzYW1wbGVzYW1wbGVJTHQggCwABAAAAAQAAAAAXbQ3fAAAAAAdMAwAIAAAAFRvcC9Ub3AvbGFzdHRh"
        "aWzAdXoAwCQAHAAAABwAAAAAwO08jQAAAAAdMAQAAAAAAFJBUlNyYXJzLzAuMTMuNgptYXJrZXItc2No"
        "ZW1hPTEKLUx7DkAUAAFU2D0CAAAAAAAAAAA="
    ),
    "old.rar": base64.b64decode(
        "UmFyIRoHALLvcwEBDQAAAAAAAADAdXoAwCQAHAAAABwAAAAAwO08jQAAAAAdMAQAAAAAAFJBUlNyYXJz"
        "LzAuMTMuNgptYXJrZXItc2NoZW1hPTEKo3J0IoAyAGYBAADAAwAAADodsL0AAAAAHTASACAAAABUb3Av"
        "VG9wL+2VnOq4gC50eHRzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1w"
        "bGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1w"
        "bGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1w"
        "bGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1w"
        "bGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1w"
        "bGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1wbGVzYW1w"
        "bGVzYW1wbGVzYW1wI3N7D0AUAOBsamYAAAAAAAAAAAA="
    ),
}
