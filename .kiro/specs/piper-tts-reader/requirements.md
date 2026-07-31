# Requirements Document

## Introduction

Piper TTS Reader is a lightweight macOS desktop application that provides text-to-speech functionality using the Piper TTS engine. Users paste text into a text area and have it read aloud with a selected voice. The application features a read-along display with sentence-level highlighting synchronized to audio playback, and a speed control slider for adjusting speech rate. The app shells out to the Piper CLI binary for synthesis, keeping memory usage minimal.

## Glossary

- **Application**: The Piper TTS Reader macOS desktop application
- **Piper_CLI**: The external Piper TTS command-line binary used for speech synthesis
- **Voice_Model**: A paired `.onnx` model file and `.json` configuration file representing a Piper voice
- **Models_Directory**: The local filesystem directory where Voice_Model files are stored
- **Voice_Manager**: The component responsible for discovering and loading Voice_Model files
- **TTS_Engine**: The component that invokes Piper_CLI as a subprocess to synthesize speech
- **Audio_Player**: The component that plays synthesized WAV audio through the system audio output via rodio
- **Text_Tracker**: The component that maps audio playback position to text position for highlighting
- **Speed_Control**: The component managing speech rate via Piper's `--length-scale` parameter
- **Length_Scale**: Piper's CLI parameter controlling speech duration (0.5 = fastest, 2.0 = slowest, 1.0 = normal)
- **TextSpan**: A byte-offset range (start, end) identifying a segment of the input text
- **TimedSegment**: A sentence of text paired with its audio start and end timestamps
- **SynthesisResult**: The combined output of synthesis containing audio data and timing segments

## Requirements

### Requirement 1: Text Input

**User Story:** As a user, I want to paste or type text into the application, so that I can have it read aloud.

#### Acceptance Criteria

1. THE Application SHALL provide a multi-line text area for entering or pasting text, accepting input up to 100,000 characters in length
2. WHEN a user enters text into the text area, THE Application SHALL retain the text content until the user modifies or clears it
3. IF the text area is empty or contains only whitespace characters when the user clicks Play, THEN THE Application SHALL not initiate synthesis and SHALL display a status message indicating no text is available
4. IF the user enters text that exceeds 100,000 characters, THEN THE Application SHALL prevent further input and SHALL display a status message indicating the maximum length has been reached

### Requirement 2: Voice Discovery

**User Story:** As a user, I want the application to find available voices on my system, so that I can choose which voice reads my text.

#### Acceptance Criteria

1. WHEN the Application starts, THE Voice_Manager SHALL scan the Models_Directory for Voice_Model files, where the Models_Directory is located at `~/.local/share/piper-reader/models/`
2. WHEN scanning the Models_Directory, THE Voice_Manager SHALL identify valid Voice_Model files as pairs where an `.onnx` model file and a `.json` configuration file share the same filename stem (e.g., `en_US-amy-medium.onnx` and `en_US-amy-medium.onnx.json`)
3. WHEN valid Voice_Model files are found, THE Application SHALL populate a voice selection dropdown with the discovered voices displaying name, language, and quality as parsed from the `.json` configuration file
4. IF no valid Voice_Model files are found in the Models_Directory, THEN THE Application SHALL display the voice dropdown as visible but empty, alongside a message indicating no voices are available and where to obtain them
5. IF the Models_Directory does not exist or is not readable, THEN THE Application SHALL treat it as containing no valid Voice_Model files and display the same message as when no voices are found
6. IF a `.json` configuration file exists but cannot be parsed, THEN THE Voice_Manager SHALL skip that Voice_Model pair and continue scanning remaining files

### Requirement 3: Voice Selection

**User Story:** As a user, I want to select a voice from available options, so that I can choose the voice that reads my text.

#### Acceptance Criteria

1. THE Application SHALL display a dropdown containing all discovered Voice_Model entries, showing each voice's name, language, and quality
2. WHEN a user selects a voice from the dropdown, THE Application SHALL store that selection and use the selected Voice_Model for the next synthesis operation
3. IF at least one Voice_Model is discovered, THEN THE Application SHALL select the first Voice_Model in the dropdown list as the default selection
4. IF the currently selected Voice_Model is no longer available upon initiating playback, THEN THE Application SHALL select the first available Voice_Model, display a status message indicating the previously selected voice is unavailable, and use the newly selected voice for synthesis

### Requirement 4: Speech Synthesis

**User Story:** As a user, I want to hear my text read aloud, so that I can consume written content as audio.

#### Acceptance Criteria

1. WHEN the user clicks Play with non-empty text (at least 1 character, maximum 100,000 characters) and a selected voice, THE TTS_Engine SHALL invoke Piper_CLI as a subprocess to synthesize the text
2. WHEN invoking Piper_CLI, THE TTS_Engine SHALL pass the text via stdin and the selected Voice_Model path and config path as arguments
3. WHEN invoking Piper_CLI, THE TTS_Engine SHALL pass the current Length_Scale value (in the range 0.5 to 2.0 inclusive) as the `--length-scale` argument
4. WHILE synthesis is in progress, THE Application SHALL display a "Synthesizing" status and execute synthesis on a background thread so that UI frame updates continue within 16ms
5. WHEN synthesis completes successfully, THE TTS_Engine SHALL produce a SynthesisResult containing WAV audio data (non-empty byte buffer with sample rate and channel count) and an ordered list of timing segments that collectively span the entire input text
6. IF Piper_CLI exits with a non-zero status code or produces no audio output, THEN THE Application SHALL transition to Error state and display an error message indicating the failure reason from Piper's stderr output
7. IF synthesis does not complete within 60 seconds, THEN THE TTS_Engine SHALL terminate the Piper_CLI subprocess, track the outcome as a timeout, and THE Application SHALL transition to Error state with a message indicating a synthesis timeout

### Requirement 5: Audio Playback

**User Story:** As a user, I want to hear synthesized speech through my speakers, so that I can listen to the text content.

#### Acceptance Criteria

1. WHEN synthesis completes successfully, THE Audio_Player SHALL verify that the system audio output device is available, and IF it is not available, THEN THE Application SHALL display an error message indicating the audio output problem and return to Idle state without attempting playback
2. WHEN the system audio output device is available and synthesis completes successfully, THE Audio_Player SHALL begin playing the synthesized audio through the system audio output within 500 milliseconds
3. WHILE audio is playing, THE Audio_Player SHALL report the current playback position as elapsed Duration with a granularity of at least once per UI frame (approximately every 16 milliseconds)
4. WHEN the user clicks Stop during playback, THE Audio_Player SHALL stop playback within 100 milliseconds and THE Application SHALL return to Idle state
5. WHEN playback completes naturally, THE Application SHALL return to Idle state
6. IF the audio device becomes unavailable during playback, THE Audio_Player SHALL immediately stop playback and THE Application SHALL display an error message indicating the audio output problem and return to Idle state
7. IF the synthesized audio data cannot be decoded as valid WAV, THEN THE Application SHALL display an error message indicating the audio format failure and return to Idle state

### Requirement 6: Read-Along Display

**User Story:** As a user, I want to see which sentence is currently being spoken, so that I can follow along with the text while listening.

#### Acceptance Criteria

1. WHILE audio playback is active, THE Text_Tracker SHALL determine the currently-spoken sentence by mapping the playback position to the TimedSegment list at least once per rendered frame (within 20 milliseconds of the actual playback position)
2. WHEN a current sentence is identified, THE Application SHALL highlight that sentence in the read-along display using a background color that is visually different from the non-highlighted text background
3. WHEN the highlighted sentence changes, THE Application SHALL auto-scroll the reading display so that the entire highlighted sentence is fully visible within the scrollable viewport
4. WHEN playback position is before the first segment or after the last segment, THE Text_Tracker SHALL return no active highlight and THE Application SHALL display all text without any highlight applied
5. WHEN timing data is unavailable from Piper_CLI, THE Text_Tracker SHALL estimate sentence timing proportionally based on character count relative to total audio duration, such that the sum of all estimated segment durations equals the total audio duration
6. WHEN playback is stopped by the user or completes naturally, THE Application SHALL remove any active sentence highlight and reset the read-along display to its non-highlighted state

### Requirement 7: Speed Control

**User Story:** As a user, I want to adjust how fast the text is read, so that I can listen at a comfortable pace.

#### Acceptance Criteria

1. THE Application SHALL provide a speed slider with a range mapping to Length_Scale values from 0.5 to 2.0, with a default value of 1.0 and a step increment of 0.1
2. THE Application SHALL display the current speed as a multiplier label formatted to one decimal place (e.g., "1.0x", "1.5x"), computed as 1.0 divided by the current Length_Scale value
3. WHILE audio playback is active, THE Application SHALL disable the speed slider
4. WHILE the Application is in Idle state, THE Application SHALL enable the speed slider for adjustment
5. IF a Length_Scale value outside the range 0.5 to 2.0 is encountered, THEN THE Speed_Control SHALL clamp the value to the nearest boundary (values below 0.5 become 0.5, values above 2.0 become 2.0)
6. WHEN the user changes the speed setting, THE Application SHALL persist the value to a configuration file and restore it on next launch
7. IF the configuration file is missing, unreadable, or contains an invalid speed value at any point (launch or runtime), THEN THE Application SHALL use the default Length_Scale value of 1.0

### Requirement 8: Application State Management

**User Story:** As a user, I want clear feedback about what the application is doing, so that I know when I can interact with it.

#### Acceptance Criteria

1. THE Application SHALL maintain exactly one of four states at all times: Idle, Synthesizing, Playing, or Error, and SHALL only transition along valid paths: Idle→Synthesizing, Synthesizing→Playing, Synthesizing→Error, Playing→Idle, Playing→Error, Error→Idle
2. WHEN the Application launches, THE Application SHALL enter the Idle state
3. WHEN transitioning from Idle to Synthesizing, THE Application SHALL run synthesis on a background thread
4. WHEN transitioning from Synthesizing to Playing, THE Application SHALL load timing data into the Text_Tracker and begin audio playback
5. IF an error occurs during synthesis, THEN THE Application SHALL transition to Error state and display an error message containing the Piper CLI stderr output
6. IF an error occurs during playback, THEN THE Application SHALL transition to Error state and display an error message indicating the audio playback failure reason
7. WHILE in Error state, THE Application SHALL allow the user to dismiss the error and return to Idle state

### Requirement 9: Piper CLI Availability

**User Story:** As a user, I want to know if the Piper binary is missing or misconfigured, so that I can fix the issue before trying to use the app.

#### Acceptance Criteria

1. WHEN the user initiates playback, IF the Piper_CLI binary is not found at the configured path or lacks execute permission, THEN THE Application SHALL display an error message indicating that Piper is not available and directing the user to install Piper or configure its path, and SHALL transition to the Error state
2. WHEN Piper_CLI exits with a non-zero status during synthesis, THE Application SHALL display an error message including up to 2048 characters of Piper_CLI's stderr output and SHALL transition to Idle state
3. WHEN the user initiates playback after a previous Piper_CLI availability error, THE Application SHALL re-check Piper_CLI binary existence and executability before attempting synthesis

### Requirement 10: Timing Data Generation

**User Story:** As a user, I want the read-along highlighting to be accurate, so that I can follow the correct sentence while listening.

#### Acceptance Criteria

1. WHEN synthesizing text, THE TTS_Engine SHALL split the input text into sentences at punctuation boundaries (period, exclamation mark, question mark, newline), where the delimiting punctuation is included as part of the preceding sentence, and empty segments resulting from consecutive delimiters or leading/trailing whitespace are excluded from the resulting TimedSegment list
2. WHEN synthesizing sentences, THE TTS_Engine SHALL record the cumulative audio start time and end time for each sentence as a TimedSegment, where the first segment starts at time zero and each subsequent segment's start_time equals the previous segment's end_time
3. THE TimedSegment list SHALL be ordered by start_time, the first segment's start_time SHALL equal zero, the last segment's end_time SHALL equal the total audio duration, and there SHALL be no gaps or overlaps between consecutive segments
4. WHEN the Text_Tracker performs a position lookup, THE Text_Tracker SHALL use binary search over the TimedSegment list to find the segment where start_time is less than or equal to the playback position and end_time is greater than the playback position, returning the FIRST matching segment when the playback position falls exactly on a boundary between two segments
5. IF the playback position is less than the first segment's start_time or greater than or equal to the last segment's end_time, THEN THE Text_Tracker SHALL return no active segment
6. THE TimedSegment list's TextSpan values SHALL cover the entire original input text without gaps or overlaps in byte offsets, such that concatenating the text of all segments in order reconstructs the original input text
