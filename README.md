# TUTOD

A desktop app that builds short quizzes around the skills asked for in the jobs you apply to. After each answer it explains the topic the way a mentor would, finds your weak spots, and asks again when you are about to forget. Runs on macOS and Windows, in English and Turkish.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/question-light.png">
  <img src="docs/images/question-dark.png" width="800" alt="A quiz question about refunds with four options and the buttons I'm sure and I'm guessing. Below it, topics are grouped as weak, growing and ready.">
</picture>

**Download:** the installers for macOS and Windows are on the [Releases page](https://github.com/istezgis/mulakat-kocu/releases/latest). They are not signed, so macOS or Windows may warn about the app or refuse to open it. The Windows app has not been tried on a real Windows computer yet. You can also build the app from source, as described below.

## How it works

- **Courses.** Four built-in courses: AI Engineer, Data Scientist / ML Engineer, Forward Deployed Engineer and AI Architectures. 72 short lessons with diagrams, read aloud while the part being explained is highlighted, plus an exam for every module and course. You can stop anywhere and pick up later. A level-by-level order covers all four courses, with six hands-on projects, a map of who does what in each role, and a printable certificate of completion. The certificate is personal: it is not official or accredited. The lessons are in Turkish for now.
- **Rounds of 7 questions.** Each round mixes questions due for review, weak topics and new questions. A question you answered today does not come back today, and a round has at most 2 questions you have seen before.
- **Level.** Automatic, Easy, Medium or Hard. Automatic picks easy questions for weak topics and hard ones for topics you are ready in. You can set a level for each topic on the Topics screen. Reviews that are due ignore the level.
- **"I'm sure" or "I'm guessing".** A question you were sure about but got wrong comes back the next day at the earliest. One you knew comes back after 3 days, then at growing intervals.
- **Mentor.** Claude Code or Codex on your computer writes new questions in the background when few are left: at most 2 batches a day, at least 5 hours apart. It does not start if less than 20% of your weekly limit is left, or less than half of your five-hour limit when that is known. You can turn this off in Settings. The mentor solves its own questions without seeing the answer, and a question that does not match is not added.
- **Preparing for a posting.** Add a job posting as PDF, DOCX or text. The mentor lists its requirements with the sentences they come from, and you see how ready you are for each posting and where your biggest gap is.
- **Company research.** When you ask for it, the mentor looks up the company online. A fact is shown only if its source page opens and mentions the company.
- **Practice.** Type a sector or a topic and get questions for it.
- **Cases.** Solve a fictional interview scenario in writing. It is scored against criteria set in advance.
- **Mock interviews.** Questions prepared from the posting, follow-up questions, and feedback on each answer, in English or Turkish. You can type, speak, or speak with your own camera on. Your speech is turned into text on your computer. You can also download a more natural voice to read the questions; it is AI-generated and works offline.
- **No terminal needed.** Connect your Claude or ChatGPT account with a button in the app. You approve it in the browser, and the app never sees your password or session data.
- **Account and usage.** See which account is connected, what percentage of your limit is left and how many tokens TUTOD has used. You can sign out from the same place.
- **Access from chat.** Add the MCP server to Claude and you can ask "where am I weak?" in a chat. For now you set it up by hand: [docs/03-mcp.md](docs/03-mcp.md) (in Turkish).

## Screenshots

Screenshots use sample data.

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/images/explanation.png" alt="After an answer: the correct option, why each other option is wrong, and a note from the mentor."><br>After an answer: why the other options are wrong, and the mentor's note</td>
    <td width="50%" valign="top"><img src="docs/images/topics.png" alt="Topics in three groups, weak, growing and ready, each with a score and a level."><br>Topics, grouped by how ready you are</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/images/job-readiness.png" alt="A job page: 63% ready, with the posting's requirements grouped as weak, growing and ready."><br>How ready you are for one posting</td>
    <td width="50%" valign="top"><img src="docs/images/mock-interview.png" alt="A mock interview question with a drawing in place of the camera picture and buttons to answer, read the question aloud, type or skip."><br>A mock interview question, with your own camera on</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/images/mock-interview-feedback.png" alt="Feedback on a mock interview: a summary, then what worked, what was missing, a strong answer and a language correction."><br>Feedback on each answer</td>
    <td width="50%" valign="top"><img src="docs/images/topics-light.png" alt="The topics screen in the light theme."><br>The light theme</td>
  </tr>
</table>

## Privacy

Your progress, job list, documents and profile are stored on your computer. Some of this is sent to the AI service you chose when the mentor works:

- **Writing questions:** your topic scores, the roles you applied for and the short profile you wrote. Company names in your job list are not sent.
- **Documents and postings:** the text of documents you add and postings you paste, including any company name in it, when the mentor reads them or writes questions, cases or mock interviews.
- **Company research:** the company name and the role, only when you ask for it. The facts found are later used when writing cases and mock interviews for that job.
- **Your answers:** case answers for scoring, and mock interview answers for follow-up questions and feedback.

In spoken and video interviews, sound and video never leave your computer; the mentor gets only the text, after you have corrected it. If no mentor is connected, none of this is sent.

The MCP server is separate: if you set it up, the chat app you connect can read your preparation status, your profile and your job list, including company names.

## Speech models

Spoken and video interviews use two kinds of model from Hugging Face. They are not in this repository or in the installer. Each one downloads only when you press its button, runs on your computer, and can be deleted in the app.

| Used for | Model | Size | License |
| --- | --- | --- | --- |
| Turning your speech into text | [Whisper large-v3-turbo](https://huggingface.co/ggerganov/whisper.cpp), an open model by OpenAI, converted for whisper.cpp (q5_0) | 547 MiB | MIT |
| The same, for less space and lower accuracy | [Whisper small](https://huggingface.co/ggerganov/whisper.cpp), converted for whisper.cpp (q5_1) | 181 MiB | MIT |
| Reading questions aloud in a more natural voice (optional) | [Supertonic 3](https://huggingface.co/supertone-oss-archive/supertonic-3) by Supertone, run with ONNX Runtime | 383 MiB | [OpenRAIL-M](crates/voice/licenses/supertonic-3-OpenRAIL-M.txt), which restricts some uses |

One Whisper model is enough. Each model stays under its own license, not TUTOD's. Supertonic 3 does not run on Intel Macs; there, the system voice reads the questions.

## Development

You need [Rust](https://rustup.rs), [Node.js 22](https://nodejs.org), [CMake](https://cmake.org/download/) and [Tauri's system prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
npm install
npm run tauri dev      # open the app; it reloads when the code changes
cargo test             # Rust tests
npm test               # interface tests
npm run tauri build    # build an installer for this computer
```

GitHub Actions builds the macOS and Windows installers when a change to `package.json`, such as a new `version`, reaches `main`. The files go to the Releases page.

## Understanding the code

Start with [docs/00-basla.md](docs/00-basla.md) (in Turkish). The docs walk through the code file by file, with C# equivalents.

## License

The source is public to read, but all rights are reserved. You have no permission to use, copy, modify or distribute it. See [LICENSE](LICENSE).

TUTOD is not affiliated with, endorsed by or sponsored by Anthropic or OpenAI.
