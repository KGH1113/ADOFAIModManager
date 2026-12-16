using NativeUmm.Cli.Protocol;
using System.Text;

namespace NativeUmm.Cli;

internal static class Program
{
    private static readonly UTF8Encoding Utf8 = new(encoderShouldEmitUTF8Identifier: false);

    /// Reads one JSON request from stdin and writes the response to stdout. With
    /// --request and --response the same exchange goes through files instead; the
    /// app uses that to run the engine elevated on Windows, where stdin cannot be passed.
    public static int Main(string[] args)
    {
        var requestFile = Option(args, "--request");
        var responseFile = Option(args, "--response");
        try
        {
            // The desktop process sends UTF-8 JSON through redirected stdin.
            // Windows console code pages must not change paths in that request.
            Console.InputEncoding = Utf8;
            Console.OutputEncoding = Utf8;
            var request = requestFile is null ? Console.In.ReadToEnd() : File.ReadAllText(requestFile, Utf8);
            Respond(responseFile, CompositionRoot.RequestHandler.Handle(
                string.IsNullOrWhiteSpace(request) ? "{}" : request));
            return 0;
        }
        catch (Exception exception)
        {
            Respond(responseFile, EngineRequestHandler.ErrorJson(exception));
            return 1;
        }
    }

    private static void Respond(string? responseFile, string json)
    {
        if (responseFile is null)
            Console.Out.Write(json);
        else
            File.WriteAllText(responseFile, json, Utf8);
    }

    private static string? Option(string[] args, string name)
    {
        var index = Array.IndexOf(args, name);
        return index >= 0 && index + 1 < args.Length ? args[index + 1] : null;
    }
}
