//! 기본은 파일별 입력이다. 명시적으로 공유한 암호도 한 번의 실행 안에서만 사용한다.
use anyhow::{Context, Result, ensure};
use std::io::{self, BufRead, IsTerminal, Read};
use zeroize::Zeroizing;

const MAX_BYTES: usize = 4096;

#[derive(Default)]
pub struct PasswordInput {
    attempted: bool,
    value: Option<Zeroizing<String>>,
}

impl PasswordInput {
    pub fn request(&mut self, from_stdin: bool) -> Result<&str> {
        if self.attempted {
            return self
                .value
                .as_ref()
                .map(|s| s.as_str())
                .context("공유 암호를 입력하지 않았습니다");
        }
        self.attempted = true;
        let stdin = io::stdin();
        let value = if from_stdin {
            ensure!(
                !stdin.is_terminal(),
                "터미널에서는 --password-stdin을 빼고 암호를 입력하세요"
            );
            let mut line = Zeroizing::new(String::with_capacity(MAX_BYTES + 2));
            stdin
                .lock()
                .take((MAX_BYTES + 2) as u64)
                .read_line(&mut line)
                .context("표준 입력에서 UTF-8 암호를 읽을 수 없습니다")?;
            if line.ends_with('\n') {
                line.pop();
                if line.ends_with('\r') {
                    line.pop();
                }
            }
            line
        } else {
            ensure!(
                stdin.is_terminal(),
                "암호가 필요합니다. 터미널에서 실행하거나 --password-stdin을 사용하세요"
            );
            Zeroizing::new(
                rpassword::prompt_password("압축 암호 (빈 입력은 취소) > ")
                    .context("터미널에서 암호를 읽을 수 없습니다")?,
            )
        };
        ensure!(!value.is_empty(), "암호 입력이 없어 해제하지 않았습니다");
        ensure!(value.len() <= MAX_BYTES, "암호 입력 길이 초과");
        Ok(self.value.insert(value).as_str())
    }
}
