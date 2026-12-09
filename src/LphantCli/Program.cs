using System;
using System.IO;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;

namespace LphantCli
{
    internal static class Program
    {
        // Verified build of the 3.51 kernel used for the mapping above.
        private const string KnownKernelSha256 =
            "20fb2ff1d5d0af2e998e2f9a872e19663915e0d7ccf97e86221cb0d636d10a8b";

        private sealed class ApiBinding
        {
            public Type KernelType;
            public Type GatewayType;
            public FieldInfo GatewayField;
            public MethodInfo StartMethod;
            public MethodInfo CloseMethod;
            public ConstructorInfo SessionCtor;
        }

        private static int Main(string[] args)
        {
            try
            {
                return Run(args);
            }
            catch (Exception ex)
            {
                Exception inner = Unwrap(ex);
                Console.Error.WriteLine("lphant-cli: " + inner.Message);
                if (Environment.GetEnvironmentVariable("LPHANT_CLI_DEBUG") == "1")
                {
                    Console.Error.WriteLine(inner);
                }
                return 1;
            }
        }

        private static int Run(string[] args)
        {
            string kernelArg = null;
            bool apiCheck = false;
            bool noLock = Environment.GetEnvironmentVariable("LPHANT_CLI_NO_LOCK") == "1";
            bool noWebPatch = Environment.GetEnvironmentVariable("LPHANT_CLI_NO_WEB_PATCH") == "1";
            bool discover = false;

            for (int i = 0; i < args.Length; i++)
            {
                switch (args[i])
                {
                    case "--version":
                        Console.WriteLine("lphant-cli " + HostCommands.Version +
                                          " (Lphant 3.51 console port)");
                        return 0;
                    case "--api-check":
                        apiCheck = true;
                        break;
                    case "--no-lock":
                        noLock = true;
                        break;
                    case "--no-web-patch":
                        noWebPatch = true;
                        break;
                    case "--discover":
                        discover = true;
                        break;
                    case "--kernel":
                        if (i + 1 >= args.Length)
                        {
                            throw new ArgumentException("--kernel requires a path");
                        }
                        kernelArg = args[++i];
                        break;
                    case "-h":
                    case "--help":
                        PrintUsage();
                        return 0;
                    default:
                        if (args[i].StartsWith("-"))
                        {
                            throw new ArgumentException("unknown option: " + args[i]);
                        }
                        kernelArg = args[i];
                        break;
                }
            }

            string kernelDll = ResolveKernelDll(kernelArg);
            string originalDll = kernelDll;
            string originalSha = Sha256(originalDll);

            string patchNote = null;
            if (!noWebPatch)
            {
                kernelDll = WebStatusLinePatch.Prepare(originalDll, out patchNote);
            }
            if (patchNote != null)
            {
                Console.WriteLine("lphant-cli: " + patchNote);
            }

            string kernelDir = Path.GetDirectoryName(kernelDll);

            AppDomain.CurrentDomain.AssemblyResolve += (sender, e) =>
            {
                string simple = new AssemblyName(e.Name).Name;
                string candidate = Path.Combine(kernelDir, simple + ".dll");
                return File.Exists(candidate) ? Assembly.LoadFrom(candidate) : null;
            };

            string sha = originalSha;
            bool knownBuild = string.Equals(sha, KnownKernelSha256, StringComparison.OrdinalIgnoreCase);

            KernelProfile profile = KernelProfile.V351;
            if (discover)
            {
                profile = StructuralDiscovery.Discover(kernelDll);
                Console.WriteLine("lphant-cli: structural profile: kernel=" + profile.KernelType +
                                  " gateway=" + profile.GatewayArrayField +
                                  " start=" + profile.StartMethod + " close=" + profile.CloseMethod +
                                  " session=" + profile.SessionType);
            }

            Assembly kernelAssembly = Assembly.LoadFrom(kernelDll);
            ApiBinding api;
            try
            {
                api = ResolveApi(kernelAssembly, profile);
            }
            catch (InvalidOperationException)
            {
                if (discover)
                {
                    throw;
                }
                // Unknown build: fall back to structural discovery.
                profile = StructuralDiscovery.Discover(kernelDll);
                Console.WriteLine("lphant-cli: profile names did not match, using structural discovery");
                api = ResolveApi(kernelAssembly, profile);
            }

            if (apiCheck)
            {
                Console.WriteLine("lphant-cli: kernel " + kernelDll);
                if (!knownBuild)
                {
                    Console.Error.WriteLine("lphant-cli: warning: eLePhant.dll is not the verified 3.51 build");
                    Console.Error.WriteLine("lphant-cli:   expected " + KnownKernelSha256);
                    Console.Error.WriteLine("lphant-cli:   actual   " + sha);
                }
                Console.WriteLine("api-check: ok");
                Console.WriteLine("  kernel type  : " + api.KernelType.FullName);
                Console.WriteLine("  gateway type : " + api.GatewayType.FullName);
                Console.WriteLine("  start        : " + api.StartMethod.Name + "()");
                Console.WriteLine("  close        : " + api.CloseMethod.Name + "()");
                Console.WriteLine("  session ctor : " + api.SessionCtor.DeclaringType.FullName +
                                  "(gateway, Stream, Stream, bool)");
                Console.WriteLine("  profile      : " + (profile.Discovered ? "structural" : "name-based"));
                Console.WriteLine("  config dir   : " + ResolveConfigDir(kernelDir));
                return 0;
            }

            string configDir = ResolveConfigDir(kernelDir);

            Console.WriteLine("lphant-cli " + HostCommands.Version + ": kernel " + kernelDll);
            if (!knownBuild)
            {
                Console.Error.WriteLine("lphant-cli: warning: eLePhant.dll is not the verified 3.51 build");
                Console.Error.WriteLine("lphant-cli:   expected " + KnownKernelSha256);
                Console.Error.WriteLine("lphant-cli:   actual   " + sha);
            }

            InstanceLock instanceLock = null;
            if (!noLock)
            {
                string lockError;
                instanceLock = InstanceLock.Acquire(configDir, out lockError);
                if (instanceLock == null)
                {
                    Console.Error.WriteLine("lphant-cli: " + lockError);
                    return 3;
                }
            }

            HostCommands host = null;

            try
            {
                using (SignalGuard guard = new SignalGuard())
                {
                    Console.WriteLine("Starting lphant!");
                    object kernel = Activator.CreateInstance(api.KernelType);
                    Array gateways = (Array)api.GatewayField.GetValue(null);
                    object gateway = gateways.GetValue(0);
                    if (gateway == null)
                    {
                        throw new InvalidOperationException("kernel did not create a gateway instance");
                    }

                    // Start the kernel before reading stdin: StartKernel also
                    // touches the web listener, and a "web on" racing with it
                    // could leave the listener half-initialized.
                    api.StartMethod.Invoke(null, null);

                    host = new HostCommands(new KernelConfig(api.KernelType, configDir));

                    LineStream stdin = new LineStream(
                        Console.OpenStandardInput(),
                        delegate(string line, LineStream stream)
                        {
                            return host != null && host.TryHandle(line, stream);
                        });
                    guard.SetAction(delegate() { stdin.RequestExit(); });

                    Stream stdout = Console.OpenStandardOutput();
                    bool closed = false;
                    try
                    {
                        api.SessionCtor.Invoke(new[] { gateway, stdout, stdin, (object)true });
                    }
                    finally
                    {
                        if (!closed)
                        {
                            closed = true;
                            Console.WriteLine("Closing lphant!");
                            api.CloseMethod.Invoke(null, null);
                            Console.WriteLine("lphant closed");
                        }
                        GC.KeepAlive(kernel);
                    }
                }
            }
            finally
            {
                if (instanceLock != null)
                {
                    instanceLock.Dispose();
                }
            }

            return 0;
        }

        private static ApiBinding ResolveApi(Assembly kernelAssembly, KernelProfile profile)
        {
            Type kernelType = kernelAssembly.GetType(profile.KernelType, false);
            Type sessionType = kernelAssembly.GetType(profile.SessionType, false);
            if (kernelType == null || sessionType == null)
            {
                throw new InvalidOperationException(
                    "kernel does not expose the expected obfuscated types (" +
                    profile.KernelType + ", " + profile.SessionType + ")");
            }

            FieldInfo gatewayField = kernelType.GetField(
                profile.GatewayArrayField, BindingFlags.Public | BindingFlags.Static);
            if (gatewayField == null || !gatewayField.FieldType.IsArray)
            {
                throw new InvalidOperationException(
                    "kernel type has no static gateway array field '" +
                    profile.GatewayArrayField + "'");
            }

            Type gatewayType = gatewayField.FieldType.GetElementType();
            if (!typeof(MarshalByRefObject).IsAssignableFrom(gatewayType))
            {
                throw new InvalidOperationException(
                    "gateway type '" + gatewayType.FullName + "' does not derive from MarshalByRefObject");
            }

            MethodInfo startMethod = FindStaticVoid(kernelType, profile.StartMethod);
            MethodInfo closeMethod = FindStaticVoid(kernelType, profile.CloseMethod);
            ConstructorInfo sessionCtor = sessionType.GetConstructor(new[]
            {
                gatewayType, typeof(Stream), typeof(Stream), typeof(bool)
            });
            if (startMethod == null || closeMethod == null || sessionCtor == null)
            {
                throw new InvalidOperationException(
                    "kernel API does not match the 3.51 profile " +
                    "(start=" + (startMethod != null) +
                    ", close=" + (closeMethod != null) +
                    ", sessionCtor=" + (sessionCtor != null) + ")");
            }

            return new ApiBinding
            {
                KernelType = kernelType,
                GatewayType = gatewayType,
                GatewayField = gatewayField,
                StartMethod = startMethod,
                CloseMethod = closeMethod,
                SessionCtor = sessionCtor,
            };
        }

        private static MethodInfo FindStaticVoid(Type type, string name)
        {
            foreach (MethodInfo m in type.GetMethods(
                BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static))
            {
                if (m.Name == name && m.ReturnType == typeof(void) && m.GetParameters().Length == 0)
                {
                    return m;
                }
            }
            return null;
        }

        /// <summary>
        /// Mirrors the kernel's own config lookup (ah.a): config.xml next to
        /// eLePhant.dll when present, otherwise $XDG_DATA_HOME/Lphant.
        /// </summary>
        private static string ResolveConfigDir(string kernelDir)
        {
            if (File.Exists(Path.Combine(kernelDir, "config.xml")))
            {
                return kernelDir;
            }
            return Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "Lphant");
        }

        private static string ResolveKernelDll(string arg)
        {
            if (string.IsNullOrEmpty(arg))
            {
                string env = Environment.GetEnvironmentVariable("LPHANT_KERNEL");
                if (!string.IsNullOrEmpty(env))
                {
                    arg = env;
                }
                else
                {
                    string local = Path.Combine(
                        AppDomain.CurrentDomain.BaseDirectory, "eLePhant.dll");
                    arg = File.Exists(local) ? local : "vendor/lphant-3.51/app/eLePhant.dll";
                }
            }

            string path = Path.GetFullPath(arg);
            if (Directory.Exists(path))
            {
                path = Path.Combine(path, "eLePhant.dll");
            }
            if (!File.Exists(path))
            {
                throw new FileNotFoundException("eLePhant.dll not found: " + path);
            }
            return path;
        }

        private static string Sha256(string path)
        {
            using (FileStream fs = File.OpenRead(path))
            using (SHA256 sha = SHA256.Create())
            {
                StringBuilder sb = new StringBuilder();
                foreach (byte b in sha.ComputeHash(fs))
                {
                    sb.Append(b.ToString("x2"));
                }
                return sb.ToString();
            }
        }

        private static Exception Unwrap(Exception ex)
        {
            while (ex is TargetInvocationException && ex.InnerException != null)
            {
                ex = ex.InnerException;
            }
            return ex;
        }

        private static void PrintUsage()
        {
            Console.WriteLine("usage: lphant-cli [--kernel PATH] [--api-check] [--discover] [--no-lock] [--no-web-patch] [--version]");
            Console.WriteLine();
            Console.WriteLine("  --kernel PATH   directory containing eLePhant.dll (default:");
            Console.WriteLine("                  $LPHANT_KERNEL or vendor/lphant-3.51/app)");
            Console.WriteLine("  --api-check     verify the obfuscated 3.51 API mapping and exit");
            Console.WriteLine("  --no-lock       do not take the single-instance lock (tests)");
            Console.WriteLine("  --no-web-patch  do not patch the kernel HTTP/1.x status line");
            Console.WriteLine("  --discover      resolve the obfuscated API structurally instead of by name");
            Console.WriteLine("  --version       print version and exit");
            Console.WriteLine();
            Console.WriteLine("The telnet console reads commands from stdin. Kernel commands: help,");
            Console.WriteLine("status, files, servers, uploads, setconfig, setpass, exit.");
            Console.WriteLine("Host commands:");
            Console.WriteLine("  version                 print lphant-cli and kernel version");
            Console.WriteLine("  web [status]            show web interface state");
            Console.WriteLine("  web on [port]           enable the kernel web UI (default port 4711)");
            Console.WriteLine("  web off                 disable the web UI");
            Console.WriteLine("  web url | web open      print / open the web UI URL");
        }
    }
}
