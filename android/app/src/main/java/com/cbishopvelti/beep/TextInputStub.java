package com.cbishopvelti.beep;

import android.app.Activity;
import android.content.Context;
import android.os.Build;
import android.text.Editable;
import android.text.InputType;
import android.text.Selection;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewTreeObserver;
import android.view.WindowInsets;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

/**
 * The text box the keyboard talks to, for src/ime.rs (as blink's). Without one Android
 * only hands the NativeActivity single key presses, so a swiped word, a
 * suggestion or autocorrect goes nowhere. This invisible view holds focus and
 * gives the keyboard an input connection that passes each thing it does
 * straight to Rust. It keeps a copy of what was typed since the keyboard last
 * started afresh, which the keyboard reads to place spaces and pick words.
 * It also tells Rust how much of the screen the keyboard covers, since the
 * app draws edge to edge and Android doesn't shrink a NativeActivity's window.
 */
public final class TextInputStub extends View {
    // NativeActivity loads the library without telling Java about it, so
    // without this a native call fails until another stub has loaded it.
    // The keyboard's height is reported on the first layout, at startup.
    static {
        System.loadLibrary("beep_android");
    }

    private static TextInputStub view;

    /** What the field holds: src/ime.rs's Field. */
    private static final int TEXT = 0, NUMBER = 1, DECIMAL = 2;

    private int generation;
    private int field = TEXT;
    /**
     * Whether a text field in the app has focus. Only then is this view a
     * focused text editor: a focused editor is all Android needs to open the
     * keyboard by itself, as it did on startup.
     */
    private boolean active;
    private Connection connection;

    private int keyboard = -1;

    private TextInputStub(Context context) {
        super(context);
        // The keyboard showing or hiding lays the window out again.
        getViewTreeObserver().addOnGlobalLayoutListener(
                (ViewTreeObserver.OnGlobalLayoutListener) this::reportKeyboard);
    }

    @Override
    public WindowInsets onApplyWindowInsets(WindowInsets insets) {
        WindowInsets r = super.onApplyWindowInsets(insets);
        reportKeyboard();
        return r;
    }

    /** How far the keyboard reaches up from the bottom of the screen, in pixels. */
    @SuppressWarnings("deprecation")
    private void reportKeyboard() {
        // The window's own insets: the ones passed down may be used up.
        WindowInsets insets = getRootWindowInsets();
        int px = 0;
        if (insets != null) {
            if (Build.VERSION.SDK_INT >= 30) {
                px = insets.getInsets(WindowInsets.Type.ime()).bottom;
            } else if (insets.getSystemWindowInsetBottom() > insets.getStableInsetBottom()) {
                px = insets.getSystemWindowInsetBottom();
            }
        }
        if (px != keyboard) {
            keyboard = px;
            nativeKeyboard(px);
        }
    }

    /**
     * Adds the view to the activity, once. Opening the app again after it was
     * closed from recents (the process kept alive) is a new activity, which
     * gets a view of its own.
     */
    public static void attach(final Activity activity) {
        activity.runOnUiThread(() -> {
            if (view != null && view.getContext() == activity) {
                return;
            }
            view = new TextInputStub(activity);
            activity.addContentView(view, new ViewGroup.LayoutParams(1, 1));
        });
    }

    /**
     * Starts the keyboard afresh: another field, or the cursor moved. With
     * `active` false no field has focus, and the keyboard goes away.
     */
    public static void restart(final Activity activity, final int generation, final int field,
            final boolean active) {
        activity.runOnUiThread(() -> {
            if (view == null) {
                return;
            }
            view.generation = generation;
            view.field = field;
            if (view.connection != null) {
                view.connection.live = false;
                view.connection = null;
            }
            InputMethodManager imm =
                    (InputMethodManager) activity.getSystemService(Context.INPUT_METHOD_SERVICE);
            view.active = active;
            view.setFocusable(active);
            view.setFocusableInTouchMode(active);
            if (active) {
                view.requestFocus();
                imm.restartInput(view);
                // Once the focus has reached the keyboard.
                view.post(() -> {
                    if (view.active) {
                        imm.showSoftInput(view, 0);
                    }
                });
            } else {
                view.clearFocus();
                imm.hideSoftInputFromWindow(view.getWindowToken(), 0);
                imm.restartInput(view);
            }
        });
    }

    @Override
    public boolean onCheckIsTextEditor() {
        return active;
    }

    /** android-activity shows the keyboard for the window's decor view. */
    @Override
    public boolean checkInputConnectionProxy(View v) {
        return true;
    }

    @Override
    public InputConnection onCreateInputConnection(EditorInfo info) {
        if (field == NUMBER || field == DECIMAL) {
            // The number pad (with its point for a decimal), whose Done key
            // comes as Enter: the field takes what was typed and the
            // keyboard goes.
            info.inputType = InputType.TYPE_CLASS_NUMBER
                    | (field == DECIMAL ? InputType.TYPE_NUMBER_FLAG_DECIMAL : 0);
            info.imeOptions = EditorInfo.IME_ACTION_DONE
                    | EditorInfo.IME_FLAG_NO_FULLSCREEN
                    | EditorInfo.IME_FLAG_NO_EXTRACT_UI;
        } else {
            info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT;
            info.imeOptions = EditorInfo.IME_ACTION_NONE
                    | EditorInfo.IME_FLAG_NO_ENTER_ACTION
                    | EditorInfo.IME_FLAG_NO_FULLSCREEN
                    | EditorInfo.IME_FLAG_NO_EXTRACT_UI;
        }
        info.initialSelStart = 0;
        info.initialSelEnd = 0;
        if (connection != null) {
            connection.live = false;
        }
        connection = new Connection(this, generation);
        return connection;
    }

    private static native void nativeCompose(int generation, String text);

    private static native void nativeCommit(int generation, String text);

    private static native void nativeDelete(int generation, int before, int after);

    private static native void nativeRecompose(int generation, int back, String text);

    private static native void nativeKey(int generation, int keyCode);

    private static native void nativeKeyboard(int px);

    private static final class Connection extends BaseInputConnection {
        final TextInputStub view;
        final int generation;
        boolean live = true;

        Connection(TextInputStub view, int generation) {
            super(view, true);
            this.view = view;
            this.generation = generation;
        }

        /** Tells the keyboard where the cursor and the word it is working on are. */
        private void report() {
            Editable e = getEditable();
            InputMethodManager imm = (InputMethodManager)
                    view.getContext().getSystemService(Context.INPUT_METHOD_SERVICE);
            imm.updateSelection(view, Selection.getSelectionStart(e), Selection.getSelectionEnd(e),
                    getComposingSpanStart(e), getComposingSpanEnd(e));
        }

        private String composing() {
            Editable e = getEditable();
            int a = getComposingSpanStart(e);
            int b = getComposingSpanEnd(e);
            if (a < 0 || b < 0) {
                return null;
            }
            return e.subSequence(Math.min(a, b), Math.max(a, b)).toString();
        }

        @Override
        public boolean setComposingText(CharSequence text, int newCursorPosition) {
            if (!live) {
                return false;
            }
            nativeCompose(generation, text.toString());
            boolean r = super.setComposingText(text, newCursorPosition);
            report();
            return r;
        }

        @Override
        public boolean commitText(CharSequence text, int newCursorPosition) {
            if (!live) {
                return false;
            }
            nativeCommit(generation, text.toString());
            boolean r = super.commitText(text, newCursorPosition);
            report();
            return r;
        }

        @Override
        public boolean finishComposingText() {
            if (!live) {
                return false;
            }
            String word = composing();
            if (word != null) {
                nativeCommit(generation, word);
            }
            boolean r = super.finishComposingText();
            report();
            return r;
        }

        @Override
        public boolean setComposingRegion(int start, int end) {
            if (!live) {
                return false;
            }
            Editable e = getEditable();
            int a = Math.max(0, Math.min(Math.min(start, end), e.length()));
            int b = Math.max(0, Math.min(Math.max(start, end), e.length()));
            int cursor = Selection.getSelectionEnd(e);
            if (cursor < b) {
                // Only a word that ends at or before the cursor.
                return false;
            }
            String word = composing();
            if (word != null) {
                nativeCommit(generation, word);
                super.finishComposingText();
            }
            String text = e.subSequence(a, b).toString();
            int back = Character.codePointCount(e, b, cursor);
            nativeRecompose(generation, back, text);
            boolean r = super.setComposingRegion(a, b);
            // Rust moves the field's cursor back to the end of the word too.
            Selection.setSelection(e, b);
            report();
            return r;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            if (!live) {
                return false;
            }
            Editable e = getEditable();
            int cursor = Selection.getSelectionEnd(e);
            before = Character.codePointCount(e, Math.max(0, cursor - before), cursor);
            after = Character.codePointCount(e, cursor, Math.min(e.length(), cursor + after));
            return deleteCodePoints(before, after);
        }

        @Override
        public boolean deleteSurroundingTextInCodePoints(int before, int after) {
            if (!live) {
                return false;
            }
            return deleteCodePoints(before, after);
        }

        private boolean deleteCodePoints(int before, int after) {
            String word = composing();
            if (word != null) {
                nativeCommit(generation, word);
                super.finishComposingText();
            }
            nativeDelete(generation, before, after);
            boolean r = super.deleteSurroundingTextInCodePoints(before, after);
            report();
            return r;
        }

        @Override
        public boolean setSelection(int start, int end) {
            // The field's cursor is egui's; keep the keyboard's copy as it was.
            return live;
        }

        @Override
        public boolean sendKeyEvent(KeyEvent event) {
            if (!live) {
                return false;
            }
            int action = event.getAction();
            if (action == KeyEvent.ACTION_MULTIPLE && event.getCharacters() != null) {
                return commitText(event.getCharacters(), 1);
            }
            if (action != KeyEvent.ACTION_DOWN) {
                return true;
            }
            int code = event.getKeyCode();
            int ch = event.getUnicodeChar();
            Editable e = getEditable();
            String word = composing();
            super.finishComposingText();
            int a = Math.min(Selection.getSelectionStart(e), Selection.getSelectionEnd(e));
            int b = Math.max(Selection.getSelectionStart(e), Selection.getSelectionEnd(e));
            if (code == KeyEvent.KEYCODE_DEL) {
                if (a == b && a > 0) {
                    a -= Character.charCount(Character.codePointBefore(e, a));
                }
                e.delete(a, b);
            } else if (code == KeyEvent.KEYCODE_FORWARD_DEL) {
                if (a == b && b < e.length()) {
                    b += Character.charCount(Character.codePointAt(e, b));
                }
                e.delete(a, b);
            } else if (code == KeyEvent.KEYCODE_ENTER) {
                e.replace(a, b, "\n");
            } else if (ch != 0 && (ch & KeyCharacterMap.COMBINING_ACCENT) == 0) {
                // A character key: type it like any other text, after the word.
                if (word != null) {
                    nativeCommit(generation, word);
                }
                String text = new String(Character.toChars(ch));
                nativeCommit(generation, text);
                e.replace(a, b, text);
                report();
                return true;
            }
            nativeKey(generation, code);
            report();
            return true;
        }
    }
}
