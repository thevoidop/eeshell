```text
                                 ░██                   ░██ ░██
                                 ░██                   ░██ ░██
 ░███████   ░███████   ░███████  ░████████   ░███████  ░██ ░██
░██    ░██ ░██    ░██ ░██        ░██    ░██ ░██    ░██ ░██ ░██
░█████████ ░█████████  ░███████  ░██    ░██ ░█████████ ░██ ░██
░██        ░██               ░██ ░██    ░██ ░██        ░██ ░██
 ░███████   ░███████   ░███████  ░██    ░██  ░███████  ░██ ░██

```

Welcome to eeshell! This is a fast, lightweight and highly customizable# command line shell built completely from scratch using the Rust programming language. Whether you are looking for a reliable daily driver or a great starting point to learn how operating system shells work under the hood, eeshell has you covered.

It relies on the `rustyline` library to provide a premium typing experience, complete with live syntax highlighting, a persistent command history, and a multi-line prompt layout that you can design exactly how you want it.

---

## ✨ Detailed Features

- **Interactive Line Editing:** Every command you type is safely saved in a hidden file located at `~/.eeshell_history`. You can press the `Up` and `Down` arrow keys to cycle through your past commands. It also fully supports standard Emacs and Vi typing shortcuts.

- **Live Syntax Highlighting:** As you type, the shell acts like a smart code editor. Commands turn bold magenta, flags turn cyan, quoted strings turn yellow, and pipes or regular text stay neutral. This helps you catch missing quotes and typos instantly before you even hit enter.

- **Advanced Pipes and Redirection:** You can chain multiple programs together effortlessly.
  - Use `|` to pass the output data from one program directly into another.
  - Use `>` to overwrite a text file with new output and `>>` to add text to the end of a file.
  - Use `<` to feed a file's contents into a command.
  - Use `>>` to save error messages to a separate file, keeping your screen clean.

- **Bulletproof Custom Prompts:** Create multi-line prompts that sync perfectly. I have engineered the prompt system to bypass common visual bugs, ensuring your typing cursor never drifts away on macOS Terminal, VS Code, or iTerm2.

- **Environment Variables:** You can easily save information into variables. Set them by typing `greeting="Hello there"` and read them by typing `echo $greeting`. The shell also reads your system's global environment variables automatically.

- **Custom Aliases:** Do you type long commands frequently? Make a shortcut! Typing `alias update="sudo apt update"` saves you time and keystrokes every day.

- **Built-in Core Commands:** Some commands must be handled internally by the shell itself. eeshell natively processes `cd` (change directory), `exit` (close the shell), `status` (check the error code of the last command), `set` (list all saved variables), `unset` (delete a specific variable) and `alias` (view or create shortcuts).

---

## 🚀 Installation and First Time Setup

1.  **Prerequisites:**

- eeshell is built with Rust, so you need the Rust compiler installed on your computer. If you do not have it yet, open your current terminal and run this installer script:
  ```bash
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```
- Once that is done, restart your terminal to make sure the 'cargo' command works.

2.  **Build and Run the Shell:**

- Download the source code to your machine, open a terminal in that folder, and tell Cargo to compile the optimized version of the shell:
  ```bash
  cargo build --release
  ```
- After it finishes building, you can start the shell by running:
  ```bash
  cargo run
  ```
  Tip: If you want to use eeshell anywhere, copy the compiled binary file from the `target/release/eeshell` folder into your system's `/usr/local/bin` folder.

3.  **The Configuration File:**
    - The very first time you launch eeshell, it automatically creates a settings file in your home folder called `~/.eeshellrc`.
    - This file is loaded every time the shell starts. You can open it in any text editor to add your favorite aliases and design your custom prompt.

---

## 🎨 Customizing Your Prompt

Your prompt is the text that shows up before you type a command. You can design it by changing the `PROMPT` variable inside your `~/.eeshellrc` file. The shell understands standard ANSI color codes, so you can make it very colorful.

You can use these special formatting codes to build your layout:

- `\u `will be replaced by your computer username.
- `\w `will show your current folder location. If you are in your home folder, it will show a tilde (~) to keep things clean and short.
- `\n` will break the prompt into a new line, giving you more space to type.
- `\e[...m` is used to add specific colors and text styles.

Here is a quick guide to some common color numbers you can put inside the brackets:

- 30 is _Black_, 31 is _Red_, 32 is _Green_, 33 is _Yellow_, 34 is _Blue_, 36 is _Cyan_.

- Adding a `1;` before the number makes the text bold.
- Adding a `4` instead of a `3` makes it a background color (like 44 for a Blue background).
- Finally, `\e[0m `is very important because it resets the colors back to normal.

Prompt Themes Included by Default:

- Option 1: Safe Default (This works out of the box on every terminal)

```bash
PROMPT="\n\e[100;97;1m eeshell \e[44;97;1m \u \e[46;30;1m \w \e[0m > "
```

- Option 2: Powerline Style (This looks modern but requires a special Nerd Font)

```bash
PROMPT="\n\e[44;97;1m  eeshell \e[46;34m\e[46;30;1m  \u \e[100;36m\e[100;97;1m  \w \e[0;90m\e[0m "
```

---

## 🔤 Installing Meslo Nerd Font

If you want the fancy Option 2 prompt, you need to install a Nerd Font. These fonts contain special icons that make the connected triangles look correct. I highly recommend using MesloLGS NF.

#### macOS Installation (using Homebrew):

1.  Add the custom font library to your system:

    ```bash
    brew tap homebrew/cask-fonts
    ```

2.  Install the specific font:

    ```bash
    brew install --cask font-meslo-lg-nerd-font
    ```

#### Linux Installation:

1.  Download the font files directly from GitHub:
    ```bash
    wget https://github.com/ryanoasis/nerd-fonts/releases/download/v3.0.2/Meslo.zip
    ```
2.  Extract the files and move them to your local fonts folder:
    ```bash
    unzip Meslo.zip -d ~/.local/share/fonts
    ```
3.  Tell your system to refresh its font cache:
    ```bash
    fc-cache -fv
    ```

#### Windows Installation:

1.  Download the Meslo.zip file from the Nerd Fonts GitHub releases page.
2.  Extract the downloaded zip file into a new folder.
3.  Select all the files ending in .ttf, right-click them, and choose Install.

### 🔧 Applying the Font in Your Terminal

Just installing the font is not enough, you must tell your terminal program to use it.

- **macOS Terminal:** Go to Preferences, then Profiles, then Text, and change the Font to MesloLGS NF.
- **VS Code:** Open your `settings.json` and set `"terminal.integrated.fontFamily"` to `"MesloLGS NF"`.
- **iTerm2:** Go to Preferences, then Profiles, then Text, and select MesloLGS NF for the font.
- **Windows Terminal:** Open Settings, go to Defaults under Profiles, then Appearance,
  and set the Font face to MesloLGS NF.

---

## 📖 Detailed Usage Examples

#### Working with text files and pipes:

Here we find all the files in our folder, search for the word "main", and save the result.

```bash
eeshell @ user ~ > ls -la | grep "main" > search_results.txt
```

Setting and using local variables:

```bash
eeshell @ user ~ > TARGET_DIR="/var/log"

eeshell @ user ~ > cd $TARGET_DIR

eeshell @ user ~ > pwd
/var/log
```

#### Checking the exit status of your last command:

The status code is 0 if everything worked, or a higher number if there was an error.

```bash
eeshell @ user ~ > cat file_that_does_not_exist.txt
cat: file_that_does_not_exist.txt: No such file or directory

eeshell @ user ~ > status
1
```

#### Using Aliases to save time:

```bash
eeshell @ user ~ > alias mkcd="mkdir new_folder | cd new_folder"

eeshell @ user ~ > mkcd
```

---

## 🧠 Under the Hood (How it actually works)

If you are curious about how this shell processes your text, here is the exact lifecycle
of a single command from the moment you press the Enter key:

1.  **The Lexer (Tokenization):** First, eeshell reads exactly what you typed. It walks through the text character by character. If it sees a dollar sign, it immediately swaps it out for the correct variable value. It carefully tracks open quotes to make sure text with spaces stays grouped together. Finally, it chops the long sentence into a list of "Tokens" like words, pipe symbols, and redirect arrows.

2.  **The Parser (Building the Tree):** Next, the shell looks at that list of Tokens and tries to make grammatical sense of it. It groups everything into a "Pipeline". The pipeline contains individual "CommandNodes". Each CommandNode knows the name of the program to run, the arguments to pass to it and exactly which files should be used for reading data or writing output.

3.  **The Highlighter (Live Feedback):** While you are still typing (before you even hit Enter), the Highlighter is constantly re-reading your line. It keeps a tiny state machine running in the background. When it realizes you are typing the first word of a sentence, it applies magenta color codes. When you type a dash, it switches to cyan. It instantly feeds these color codes back to rustyline to draw the colorful text on your screen.

4.  **The Executor (Running the Programs):** Finally, the shell asks your computer's operating system to launch child processes. If you used a pipe (|), the Executor cleverly connects the stdout (standard output) of the first program directly into the stdin (standard input) of the second program. It then waits patiently for all the child processes to finish their jobs, collectstheir final exit status codes, and brings you back to a fresh new prompt.
