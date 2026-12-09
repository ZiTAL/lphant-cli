using System;
using System.Collections.Generic;
using System.IO;
using System.Xml;

namespace LphantCli
{
    /// <summary>
    /// Read-only view of the kernel preferences (the obfuscated `ah` object).
    /// Falls back to config.xml when the live object cannot be resolved.
    /// </summary>
    internal sealed class KernelConfig
    {
        private readonly object _config;
        private readonly System.Reflection.MethodInfo _getBool;
        private readonly System.Reflection.MethodInfo _getUShort;
        private readonly System.Reflection.MethodInfo _getString;
        private readonly System.Reflection.MethodInfo _setObject;
        private readonly string _configFile;
        private readonly Type _kernelType;

        public KernelConfig(Type kernelType, string configDir)
        {
            _kernelType = kernelType;
            _configFile = Path.Combine(configDir, "config.xml");

            System.Reflection.FieldInfo field = kernelType.GetField(
                "c", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);
            if (field != null)
            {
                _config = field.GetValue(null);
            }

            if (_config != null)
            {
                Type t = _config.GetType();
                _getBool = t.GetMethod("c", new[] { typeof(string) });
                _getUShort = t.GetMethod("t", new[] { typeof(string) });
                _getString = t.GetMethod("b", new[] { typeof(string) });
                _setObject = t.GetMethod("b", new[] { typeof(string), typeof(object) });
            }
        }

        public bool GetBool(string key)
        {
            try
            {
                if (_getBool != null)
                {
                    return (bool)_getBool.Invoke(_config, new object[] { key });
                }
            }
            catch (Exception)
            {
                // fall through to XML
            }
            string value = ReadXml(key);
            bool parsed;
            return value != null && bool.TryParse(value, out parsed) && parsed;
        }

        public ushort GetUShort(string key)
        {
            try
            {
                if (_getUShort != null)
                {
                    return (ushort)_getUShort.Invoke(_config, new object[] { key });
                }
            }
            catch (Exception)
            {
                // fall through to XML
            }
            string value = ReadXml(key);
            ushort parsed;
            return value != null && ushort.TryParse(value, out parsed) ? parsed : (ushort)0;
        }

        public string GetString(string key)
        {
            try
            {
                if (_getString != null)
                {
                    return (string)_getString.Invoke(_config, new object[] { key }) ?? "";
                }
            }
            catch (Exception)
            {
                // fall through to XML
            }
            return ReadXml(key) ?? "";
        }

        /// <summary>
        /// Updates a preference through ah.b(string, object). Unlike setconfig,
        /// this supports WebInterfacePort and raises the PropertyChanged event
        /// that makes the kernel create/destroy the HTTP listener.
        /// </summary>
        public bool Set(string key, object value)
        {
            if (_setObject == null)
            {
                return false;
            }
            try
            {
                _setObject.Invoke(_config, new[] { key, value });
                return true;
            }
            catch (Exception)
            {
                return false;
            }
        }

        public string ListenerState()
        {
            try
            {
                System.Reflection.FieldInfo field = _kernelType.GetField(
                    "ac", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);
                object listener = field != null ? field.GetValue(null) : null;
                if (listener == null)
                {
                    return "no listener";
                }
                System.Reflection.PropertyInfo active = listener.GetType().GetProperty("Active");
                object value = active != null ? active.GetValue(listener, null) : "?";
                return listener.GetType().Name + " active=" + value;
            }
            catch (Exception ex)
            {
                return "probe failed: " + ex.Message;
            }
        }

        private string ReadXml(string key)
        {
            try
            {
                if (!File.Exists(_configFile))
                {
                    return null;
                }
                XmlDocument doc = new XmlDocument();
                doc.Load(_configFile);
                string result = null;
                foreach (XmlNode node in doc.SelectNodes("/lphantKernel/properties/property"))
                {
                    if (node.Attributes == null || node.Attributes["key"] == null)
                    {
                        continue;
                    }
                    if (node.Attributes["key"].Value == key && node.Attributes["value"] != null)
                    {
                        result = node.Attributes["value"].Value;
                    }
                }
                return result;
            }
            catch (Exception)
            {
                return null;
            }
        }
    }

    /// <summary>
    /// Host-side commands that never reach the kernel: `version` and `web ...`.
    /// Everything else is forwarded to the telnet session unchanged.
    /// </summary>
    internal sealed class HostCommands
    {
        public const string Version = "0.2.0";

        private readonly KernelConfig _config;

        public HostCommands(KernelConfig config)
        {
            _config = config;
        }

        public bool TryHandle(string line, LineStream stream)
        {
            string command = line.Trim();
            if (command.Length == 0)
            {
                return false;
            }

            string[] parts = command.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
            string head = parts[0].ToLowerInvariant();

            if (head == "version")
            {
                Print("lphant-cli " + Version + " (lphant 3.51 kernel)");
                return true;
            }

            if (head != "web")
            {
                return false;
            }

            string sub = parts.Length > 1 ? parts[1].ToLowerInvariant() : "status";
            switch (sub)
            {
                case "on":
                case "enable":
                    Enable(stream, parts.Length > 2 ? parts[2] : null);
                    return true;
                case "off":
                case "disable":
                    Disable(stream);
                    return true;
                case "password":
                    Print("web: login password: " + PasswordHint());
                    return true;
                case "url":
                    PrintUrl();
                    return true;
                case "open":
                    OpenUrl();
                    return true;
                case "status":
                case "help":
                    Status();
                    return true;
                default:
                    Print("web: unknown option '" + sub + "' (use: web on [port] | off | status | url | open)");
                    return true;
            }
        }

        private void Enable(LineStream stream, string portArg)
        {
            ushort port;
            if (!string.IsNullOrEmpty(portArg))
            {
                if (!ushort.TryParse(portArg, out port) || port == 0)
                {
                    Print("web: invalid port '" + portArg + "'");
                    return;
                }
            }
            else
            {
                ushort current = _config.GetUShort("WebInterfacePort");
                port = current > 0 ? current : (ushort)4711;
            }

            // Setting the port creates the listener, then the flag enables pages.
            if (!_config.Set("WebInterfacePort", port) ||
                !_config.Set("WebInterfaceEnabled", true))
            {
                Print("web: cannot update kernel preferences");
                return;
            }

            Print("web: enabled on port " + port + " -> " + Url(port));
            Print("web: the kernel binds 0.0.0.0; use a password and a firewall");
            Print("web: login password: " + PasswordHint());
        }

        private void Disable(LineStream stream)
        {
            // Dropping the port destroys the listener; clear the flag afterwards.
            bool port = _config.Set("WebInterfacePort", (ushort)0);
            bool flag = _config.Set("WebInterfaceEnabled", false);
            if (!port || !flag)
            {
                Print("web: cannot update kernel preferences");
                return;
            }
            Print("web: disabled");
        }

        private void Status()
        {
            bool enabled = _config.GetBool("WebInterfaceEnabled");
            ushort port = _config.GetUShort("WebInterfacePort");

            Print("lphant-cli " + Version);
            if (enabled && port > 0)
            {
                Print("web: enabled on port " + port + " -> " + Url(port));
            }
            else if (port > 0)
            {
                Print("web: disabled (port " + port + " configured)");
            }
            else
            {
                Print("web: disabled (use 'web on [port]')");
            }
            Print("web: login password: " + PasswordHint());
            Print("web: listener: " + _config.ListenerState());
        }

        private void PrintUrl()
        {
            ushort port = _config.GetUShort("WebInterfacePort");
            if (port == 0)
            {
                Print("web: disabled");
                return;
            }
            Print(Url(port));
        }

        private void OpenUrl()
        {
            ushort port = _config.GetUShort("WebInterfacePort");
            if (port == 0)
            {
                Print("web: disabled");
                return;
            }
            string url = Url(port);
            try
            {
                System.Diagnostics.Process.Start("xdg-open", url);
                Print("web: opening " + url);
            }
            catch (Exception ex)
            {
                Print("web: cannot open browser: " + ex.Message);
                Print(url);
            }
        }

        private string PasswordHint()
        {
            // RemotePassword stores a hash of the value given to 'setpass', so
            // the stored string is not the login password.
            string stored = _config.GetString("RemotePassword");
            if (string.IsNullOrEmpty(stored))
            {
                return "(none; run 'setpass <password>' first)";
            }
            return "(set; use the value you gave to 'setpass')";
        }

        private static string Url(ushort port)
        {
            return "http://127.0.0.1:" + port + "/";
        }

        private static void Print(string message)
        {
            Console.WriteLine();
            Console.WriteLine("[lphant-cli] " + message);
        }
    }
}
