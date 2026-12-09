using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

public class ia
{
	private static Mutex m_a;

	private static string b;

	private DateTime c;

	private fb d;

	private static d1.g e = a;

	public ia(string[] A_0)
	{
		//IL_01ac: Unknown result type (might be due to invalid IL or missing references)
		c = DateTime.MinValue;
		Application.EnableVisualStyles();
		Application.SetCompatibleTextRenderingDefault(false);
		Console.WriteLine("Startup: loading preferences");
		ah ah2 = new ah("", "configInterface.xml", "0.01", "lphantInterface");
		ah2.b();
		bool flag = ah2.a("StartupLocal", A_1: true);
		bool flag2 = ah2.a("StartupRemote", A_1: false);
		string text = ah2.a("RemoteIP", "");
		int num = ah2.a("RemotePort", 0);
		string text2 = ah2.a("RemotePassword", "");
		if (ah2.a("OpenXPFirewall", A_1: true))
		{
			dn.b();
		}
		ah2 = null;
		d = null;
		if (A_0.Length > 0)
		{
			b = A_0[0];
		}
		Console.WriteLine("Startup: creating mutex");
		ia.m_a = new Mutex(initiallyOwned: true, "{lphantbt-DD14EC11-CB90-4956-B8F4-F5D6D708DC33}");
		if (ia.m_a.WaitOne(0, exitContext: true))
		{
			Console.WriteLine("Startup: trapping unhandled exceptions");
			AppDomain.CurrentDomain.UnhandledException += a;
			Application.ThreadException += a;
			if (flag)
			{
				Console.WriteLine("Startup: creating main form");
				Application.Run((Form)(object)(d = new fb(b, ia.m_a)));
			}
			else if (flag2)
			{
				if (num > 0 && text.Length > 0 && text2.Length > 0)
				{
					la la2 = new la();
					if (la2.a(text, text2, num))
					{
						Application.Run((Form)(object)(d = new fb(b, ia.m_a, la2.f)));
						return;
					}
					MessageBox.Show("Can not connect with the host specified in preferences", "lphant", (MessageBoxButtons)0, (MessageBoxIcon)48);
					Application.Run((Form)(object)new hm(b, ia.m_a));
				}
				else
				{
					Application.Run((Form)(object)new hm(b, ia.m_a));
				}
			}
			else
			{
				Application.Run((Form)(object)new hm(b, ia.m_a));
			}
		}
		else
		{
			a();
		}
	}

	private static void a()
	{
		d1.EnumWindows(e, 0);
	}

	public static bool a(IntPtr A_0, IntPtr A_1)
	{
		if (d1.GetProp(A_0, "{lphantbt-DD14EC11-CB90-4956-B8F4-F5D6D708DC33}") == 1)
		{
			if (b == null)
			{
				b = "";
			}
			byte[] bytes = Encoding.Default.GetBytes(b);
			IntPtr intPtr = Marshal.AllocHGlobal(bytes.Length);
			Marshal.Copy(bytes, 0, intPtr, bytes.Length);
			d1.k k10 = default(d1.k);
			k10.a = IntPtr.Zero;
			k10.b = bytes.Length;
			k10.c = intPtr;
			IntPtr intPtr2 = Marshal.AllocHGlobal(Marshal.SizeOf((object)k10));
			Marshal.StructureToPtr((object)k10, intPtr2, fDeleteOld: false);
			d1.SendMessage(A_0, 74u, A_0, intPtr2);
			Marshal.FreeHGlobal(intPtr2);
			Marshal.FreeHGlobal(intPtr);
			return false;
		}
		return true;
	}

	private void a(string A_0, string A_1, string A_2, string A_3)
	{
		//IL_008b: Unknown result type (might be due to invalid IL or missing references)
		//IL_0082: Unknown result type (might be due to invalid IL or missing references)
		if (A_1 == "System.Net.Sockets.BaseOverlappedAsyncResult.CompletionPortCallback(UInt32 errorCode, UInt32 numBytes, NativeOverlapped* nativeOverlapped)\r\nSystem.Threading._IOCompletionCallback.PerformIOCompletionCallback(UInt32 errorCode, UInt32 numBytes, NativeOverlapped* pOVERLAP)")
		{
			Thread.CurrentThread.IsBackground = true;
			Thread.CurrentThread.Suspend();
			return;
		}
		lock (this)
		{
			if (DateTime.Now - c > new TimeSpan(1, 0, 0))
			{
				c = DateTime.Now;
				gu gu2 = new gu();
				gu2.a(A_0, A_1, A_2, A_3);
				if (d != null && !d.am)
				{
					((Form)gu2).ShowDialog((IWin32Window)(object)d);
				}
				else
				{
					((Form)gu2).ShowDialog();
				}
				((Component)(object)gu2).Dispose();
			}
		}
	}

	private void a(Exception A_0)
	{
		//IL_010e: Unknown result type (might be due to invalid IL or missing references)
		//IL_0115: Expected O, but got Unknown
		//IL_00ee: Unknown result type (might be due to invalid IL or missing references)
		//IL_00f5: Expected O, but got Unknown
		string fullName = A_0.GetType().FullName;
		string message = A_0.Message;
		string text = "";
		if (A_0.InnerException != null)
		{
			text = A_0.InnerException.ToString();
			text = text.Replace("   at ", "");
			text = text.Replace("   en ", "");
			text = text.Replace("   em ", "");
			text = text.Replace("   à ", "");
		}
		string stackTrace = A_0.StackTrace;
		stackTrace = stackTrace.Replace("   at ", "");
		stackTrace = stackTrace.Replace("   en ", "");
		stackTrace = stackTrace.Replace("   em ", "");
		stackTrace = stackTrace.Replace("   à ", "");
		string text2 = fullName + "\r\n" + stackTrace + "\r\n" + text;
		try
		{
			EventLog val = new EventLog();
			val.Source = "Lphant";
			val.WriteEntry(text2, (EventLogEntryType)2);
		}
		catch
		{
			try
			{
				EventLog val2 = new EventLog();
				val2.Source = "Application Error";
				val2.WriteEntry(text2, (EventLogEntryType)2);
			}
			catch
			{
			}
		}
		a(fullName, stackTrace, text, message);
	}

	private void a(object A_0, ThreadExceptionEventArgs A_1)
	{
		a(A_1.Exception);
	}

	private void a(object A_0, UnhandledExceptionEventArgs A_1)
	{
		a((Exception)A_1.ExceptionObject);
	}
}
You are not using the latest version of the tool, please update.
Latest version is '11.2.0.10050' (yours is '9.1.0.7988')
