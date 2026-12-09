using System.Text;

namespace NativeUmm.Infrastructure.Installation;

/// <summary>
/// Changes one value in a Steam text KeyValues file and leaves every other byte as it was.
/// Steam writes these files itself, so a full rewrite could drop formatting or keys it reads
/// later; a minimal edit keeps the file as close to Steam's own output as possible.
/// Keys match case-insensitively, as Steam's KeyValues parser does.
/// </summary>
internal static class VdfEditor
{
    private enum Kind { Text, Open, Close }

    private readonly record struct Token(Kind Kind, int Start, int End, string Value);

    private sealed class Entry(Token key)
    {
        public Token Key { get; } = key;
        public Token? Value { get; set; }
        public Block? Child { get; set; }

        /// Followed by a platform conditional such as [$WIN32], so Steam may ignore it on this OS.
        public bool Conditional { get; set; }
    }

    private sealed class Block(int close)
    {
        public List<Entry> Entries { get; } = [];

        /// Index of this block's closing brace, or the end of the text for the file itself.
        public int Close { get; set; } = close;
    }

    /// Returns the value at <paramref name="path"/>/<paramref name="key"/>, or null when it is missing.
    public static string? GetValue(string text, IReadOnlyList<string> path, string key)
    {
        var root = Parse(text);
        var block = Find(root, path, out var depth);
        if (block is null || depth != path.Count)
            return null;
        var entry = Single(block, key, wantBlock: false);
        return entry?.Value?.Value;
    }

    /// <summary>
    /// Sets <paramref name="path"/>/<paramref name="key"/> to <paramref name="value"/>, creating missing
    /// blocks below the first path segment. Throws <see cref="FormatException"/> when the text is not a
    /// KeyValues file or its first segment is missing.
    /// </summary>
    public static string SetValue(string text, IReadOnlyList<string> path, string key, string value)
    {
        if (path.Count == 0)
            throw new ArgumentException("A KeyValues path needs at least its root key.", nameof(path));

        var root = Parse(text);
        var block = Find(root, path, out var depth);
        if (block is null || depth == 0)
            throw new FormatException($"Missing \"{path[0]}\" block.");

        var newline = text.Contains("\r\n", StringComparison.Ordinal) ? "\r\n" : "\n";
        if (depth == path.Count && Single(block, key, wantBlock: false)?.Value is { } token)
            return string.Concat(text.AsSpan(0, token.Start), Quote(value), text.AsSpan(token.End));

        var insert = LineStart(text, block.Close);
        var lines = new StringBuilder();
        for (var i = depth; i < path.Count; i++)
        {
            lines.Append(Indent(i)).Append(Quote(path[i])).Append(newline);
            lines.Append(Indent(i)).Append('{').Append(newline);
        }
        lines.Append(Indent(path.Count)).Append(Quote(key)).Append("\t\t").Append(Quote(value)).Append(newline);
        for (var i = path.Count - 1; i >= depth; i--)
            lines.Append(Indent(i)).Append('}').Append(newline);

        // A closing brace that shares its line with other text gets its own line first.
        var prefix = insert == block.Close && insert > 0 && text[insert - 1] != '\n' ? newline : "";
        return string.Concat(text.AsSpan(0, insert), prefix, lines.ToString(), text.AsSpan(insert));
    }

    /// Escapes <paramref name="value"/> the way Steam writes strings: backslashes and quotes.
    public static string Quote(string value) =>
        "\"" + value.Replace("\\", "\\\\", StringComparison.Ordinal).Replace("\"", "\\\"", StringComparison.Ordinal) + "\"";

    private static string Indent(int depth) => new('\t', depth);

    private static bool Matches(string left, string right) => string.Equals(left, right, StringComparison.OrdinalIgnoreCase);

    /// The start of the line holding <paramref name="index"/>, when only indentation precedes it.
    private static int LineStart(string text, int index)
    {
        var start = index;
        while (start > 0 && text[start - 1] is ' ' or '\t')
            start--;
        return start == 0 || text[start - 1] == '\n' ? start : index;
    }

    /// Follows <paramref name="path"/> as far as it exists; <paramref name="depth"/> is how many segments matched.
    private static Block? Find(Block root, IReadOnlyList<string> path, out int depth)
    {
        var block = root;
        depth = 0;
        foreach (var segment in path)
        {
            var entry = Single(block, segment, wantBlock: true);
            if (entry is null)
                return depth == 0 ? null : block;
            block = entry.Child!;
            depth++;
        }
        return block;
    }

    /// <summary>
    /// The one entry named <paramref name="key"/>, or null when there is none. A key that appears
    /// twice, carries a platform conditional or has the other shape could be one Steam ignores,
    /// so editing it is refused.
    /// </summary>
    private static Entry? Single(Block block, string key, bool wantBlock)
    {
        var matches = block.Entries.Where(e => Matches(e.Key.Value, key)).ToArray();
        if (matches.Length == 0)
            return null;
        if (matches.Length > 1 || matches[0].Conditional || (matches[0].Child is not null) != wantBlock)
            throw new FormatException($"\"{key}\" is ambiguous in this file.");
        return matches[0];
    }

    private static Block Parse(string text)
    {
        var tokens = Tokenize(text);
        var index = 0;
        var root = ParseBlock(tokens, ref index, text.Length, nested: false, depth: 0);
        if (index != tokens.Count)
            throw new FormatException("Unexpected closing brace.");
        return root;
    }

    private static Block ParseBlock(List<Token> tokens, ref int index, int end, bool nested, int depth)
    {
        if (depth > 64)
            throw new FormatException("KeyValues nesting is too deep.");
        var block = new Block(end);
        while (index < tokens.Count)
        {
            var token = tokens[index];
            if (token.Kind == Kind.Close)
            {
                if (!nested)
                    throw new FormatException("Unexpected closing brace.");
                block.Close = token.Start;
                index++;
                return block;
            }
            if (token.Kind != Kind.Text)
                throw new FormatException("Expected a key.");
            index++;
            if (index >= tokens.Count)
                throw new FormatException($"Key \"{token.Value}\" has no value.");

            var entry = new Entry(token);
            var next = tokens[index];
            if (next.Kind == Kind.Open)
            {
                index++;
                entry.Child = ParseBlock(tokens, ref index, end, nested: true, depth + 1);
            }
            else if (next.Kind == Kind.Text)
            {
                entry.Value = next;
                index++;
            }
            else
            {
                throw new FormatException($"Key \"{token.Value}\" has no value.");
            }

            // Platform conditionals such as [$WIN32] follow a value; they belong to it.
            if (index < tokens.Count && tokens[index] is { Kind: Kind.Text } conditional &&
                conditional.Value.StartsWith('[') && conditional.Value.EndsWith(']') && IsUnquoted(conditional))
            {
                entry.Conditional = true;
                index++;
            }
            block.Entries.Add(entry);
        }
        if (nested)
            throw new FormatException("Missing closing brace.");
        return block;
    }

    private static bool IsUnquoted(Token token) => token.End - token.Start == token.Value.Length;

    private static List<Token> Tokenize(string text)
    {
        var tokens = new List<Token>();
        var index = 0;
        while (index < text.Length)
        {
            var current = text[index];
            if (char.IsWhiteSpace(current) || current == '﻿')
            {
                index++;
                continue;
            }
            if (current == '/' && index + 1 < text.Length && text[index + 1] == '/')
            {
                while (index < text.Length && text[index] != '\n')
                    index++;
                continue;
            }
            if (current == '{')
            {
                tokens.Add(new(Kind.Open, index, index + 1, "{"));
                index++;
                continue;
            }
            if (current == '}')
            {
                tokens.Add(new(Kind.Close, index, index + 1, "}"));
                index++;
                continue;
            }

            var start = index;
            var value = new StringBuilder();
            if (current == '"')
            {
                index++;
                var closed = false;
                while (index < text.Length)
                {
                    var character = text[index++];
                    if (character == '"')
                    {
                        closed = true;
                        break;
                    }
                    if (character == '\\' && index < text.Length && text[index] is '\\' or '"')
                        character = text[index++];
                    value.Append(character);
                }
                if (!closed)
                    throw new FormatException("Unterminated string.");
            }
            else
            {
                while (index < text.Length && !char.IsWhiteSpace(text[index]) && text[index] is not ('{' or '}' or '"'))
                    value.Append(text[index++]);
            }
            tokens.Add(new(Kind.Text, start, index, value.ToString()));
        }
        return tokens;
    }
}
