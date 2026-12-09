public sealed class l7
{
	public const string a = "config.xml";

	public const string b = "configInterface.xml";

	internal static ah c;

	internal static a d;

	internal static eo e;

	internal static fn f;

	internal static e g;

	internal static fg h;

	internal static lq i;

	internal static br j;

	public static ff[] k = new ff[5];

	internal static g3 l;

	internal static SortedList m;

	internal static int n;

	internal static hz o;

	internal static @if p;

	internal static ll q;

	internal static j4 r;

	internal static j4 s;

	internal static le t;

	internal static h u;

	internal static am v;

	internal static az w;

	internal static cg x;

	internal static hr y;

	internal static k9 z;

	internal static ky aa;

	internal static lx ab;

	internal static de ac;

	private static bool ad;

	private static string ae;

	private static bool af;

	internal static string ag;

	internal static by ah;

	[SpecialName]
	public static uint g()
	{
		if (global::f.a().f() && !global::f.a().q())
		{
			return global::f.a().n();
		}
		if (l7.g.h() != null)
		{
			return l7.g.h().aa();
		}
		if (global::f.a().f() && global::f.a().q())
		{
			return 1u;
		}
		return 0u;
	}

	public l7()
	{
		GC.Collect();
		GC.GetTotalMemory(forceFullCollection: true);
		GC.WaitForPendingFinalizers();
		ht.a();
		GC.Collect();
		GC.GetTotalMemory(forceFullCollection: true);
		GC.WaitForPendingFinalizers();
		ad = false;
		ag = "";
		ae = 3u + "." + 51u.ToString("00");
		l7.c = new ah("", "config.xml", "0.02", "lphantKernel");
		l7.c.b((ah.a)a);
		l7.c.a((ah.b)a);
		l7.c.a((ah.c)a);
		l7.c.b();
		l7.d = new a(c(), "kernel_", "xml", l7.c.b("Language"));
		z = new k9();
		ah = new by();
		u = new h();
		q = new ll();
		l7.e = new eo();
		l7.f = new fn();
		l7.g = new e();
		l7.h = new fg();
		l7.i = new lq();
		v = new am();
		v.g();
		l7.k[0] = new ff();
		l7.k[0].a = true;
		l7.j = new br();
		if (l7.c.c("RemoteControlEnabled"))
		{
			p = new @if();
		}
		l7.m = new SortedList();
		l7.l = new g3();
		o = new hz();
		ab = new lx();
		aa = new ky();
		w = new az();
		ushort num = l7.c.t("WebInterfacePort");
		if (num > 0 && num < ushort.MaxValue)
		{
			ac = new de(num);
		}
		if (l7.c.c("TelnetInterfaceEnabled"))
		{
			y = new hr(l7.c.t("TelnetInterfacePort"));
		}
		GC.Collect();
		GC.GetTotalMemory(forceFullCollection: true);
		GC.WaitForPendingFinalizers();
	}

	internal static void f()
	{
		af = false;
		if (l7.c.c("UPNPEnabled"))
		{
			gg gg2 = new gg();
			af = gg2.a(l7.c.t("TCPPort"), l7.c.t("UDPPort"));
		}
		if (l7.c.c("AutoReconnectKad"))
		{
			global::f.a().m();
		}
		o.c();
		GC.Collect();
		GC.GetTotalMemory(forceFullCollection: true);
		GC.WaitForPendingFinalizers();
		l7.e.b();
		GC.Collect();
		GC.GetTotalMemory(forceFullCollection: true);
		GC.WaitForPendingFinalizers();
		l7.h.n();
		GC.Collect();
		GC.GetTotalMemory(forceFullCollection: true);
		GC.WaitForPendingFinalizers();
		if (ac != null)
		{
			ac.b();
			GC.Collect();
			GC.GetTotalMemory(forceFullCollection: true);
			GC.WaitForPendingFinalizers();
		}
		if (y != null)
		{
			y.c();
		}
		i2.a(Constants.Log.Notify, "INIT_KRN", e());
		l7.n = 1;
		GC.Collect();
		GC.GetTotalMemory(forceFullCollection: true);
		GC.WaitForPendingFinalizers();
		if (l7.c.c("IPFilterEnabled"))
		{
			t = new le();
			t.a(d(), "ipfilter", 128);
		}
		else
		{
			t = null;
		}
		r = new j4();
		if (l7.c.c("DownloadServerMet") && l7.c.b("ServerMetUri").Length > 0)
		{
			r.a(l7.c.b("ServerMetUri"), "", "server.met", A_3: false);
		}
		l7.g.a("", A_1: true);
		GC.Collect();
		GC.GetTotalMemory(forceFullCollection: true);
		GC.WaitForPendingFinalizers();
		l8 l10 = new l8("");
		l10.a();
		GC.Collect();
		GC.GetTotalMemory(forceFullCollection: true);
		GC.WaitForPendingFinalizers();
		string[] a_ = new string[3] { "version", "log", "statusbar" };
		try
		{
			r.a("http://www.lphant.com/Messages3/vcheck.php?version=" + 351u + "&language=" + l7.d.d(), a_, A_2: true);
			r.a(b);
		}
		catch
		{
		}
		if (l7.c.c("AutoReconnect"))
		{
			l7.g.e();
		}
	}

	private static void b(object A_0, EventArgs A_1)
	{
		r.b(b);
		r = null;
	}

	protected void k()
	{
		try
		{
			l7.c.a((ah.a)a);
			l7.c.b((ah.b)a);
			l7.c.b((ah.c)a);
			if (r != null)
			{
				r.b(a);
			}
		}
		finally
		{
			base.Finalize();
		}
	}

	public static void c(string A_0)
	{
		s = new j4();
		s.a(a);
		s.a(A_0, "", "server.met", A_3: true);
	}

	public static string a(string A_0, string A_1, string A_2, string A_3)
	{
		try
		{
			string address = "http://www.lphant.com/report/sendbug.php";
			WebClient webClient = new WebClient();
			NameValueCollection nameValueCollection = new NameValueCollection();
			nameValueCollection.Add("version", 3u + "." + 51u);
			nameValueCollection.Add("exception", A_0);
			nameValueCollection.Add("data", A_1);
			nameValueCollection.Add("inner", A_2);
			nameValueCollection.Add("exceptionmsg", A_3);
			nameValueCollection.Add("OSversion", Environment.OSVersion.ToString());
			try
			{
				string value = l7.c.b("Language");
				nameValueCollection.Add("lang", value);
			}
			catch
			{
			}
			byte[] bytes = webClient.UploadValues(address, "POST", nameValueCollection);
			string text = Encoding.UTF8.GetString(bytes);
			if (text != null)
			{
				return text;
			}
		}
		catch
		{
		}
		return "";
	}

	[SpecialName]
	public static string e()
	{
		return ae;
	}

	[SpecialName]
	public static string d()
	{
		string location = Assembly.GetExecutingAssembly().Location;
		return Path.GetDirectoryName(location) + Path.DirectorySeparatorChar;
	}

	[SpecialName]
	public static string c()
	{
		string text = d();
		return text + "Language" + Path.DirectorySeparatorChar;
	}

	private static void a(object A_0, EventArgs A_1)
	{
		if (l7.g != null)
		{
			l7.g.a("", A_1: false);
		}
		if (s != null)
		{
			s.b(a);
			s = null;
		}
	}

	internal void a(object A_0, m A_1)
	{
		switch (A_1.a())
		{
		case "TCPPort":
			A_1.a((ushort)4662);
			break;
		case "UDPPort":
			A_1.a((ushort)4672);
			break;
		case "UseEmuleProtocol":
			A_1.a(true);
			break;
		case "MaxServerFails":
			A_1.a((short)2);
			break;
		case "UserName":
			A_1.a("http://www.lphant.com");
			break;
		case "AutoReconnect":
			A_1.a(false);
			break;
		case "ICHEnabled":
			A_1.a(true);
			break;
		case "MaxUploadRate":
			A_1.a(10f);
			break;
		case "AutoExtendSearch":
			A_1.a(true);
			break;
		case "ID":
			A_1.a(0u);
			break;
		case "MaxDownloadRate":
			A_1.a(55f);
			break;
		case "MaxConnections":
			A_1.a(140);
			break;
		case "QueueLength":
			A_1.a(200);
			break;
		case "MaxSourcesPerFile":
			A_1.a(900);
			break;
		case "RemoteControlEnabled":
			A_1.a(false);
			break;
		case "DownloadServerMet":
			A_1.a(false);
			break;
		case "ServerMetUri":
			A_1.a("");
			break;
		case "AllowViewShared":
			A_1.a(Constants.AllowViewShared.Nobody);
			break;
		case "UserHash":
		{
			byte[] array4 = new byte[16];
			Random random3 = new Random();
			random3.NextBytes(array4);
			if (l7.c.a("UseEmuleProtocol", A_1: true))
			{
				array4[5] = 14;
				array4[14] = 111;
			}
			A_1.a(array4);
			break;
		}
		case "SharedFolders":
		{
			string[] array3 = new string[1];
			try
			{
				string text2 = Environment.GetFolderPath(Environment.SpecialFolder.Personal) + Path.DirectorySeparatorChar + "Lphant" + Path.DirectorySeparatorChar + "Downloads";
				Directory.CreateDirectory(text2);
				array3[0] = text2;
			}
			catch
			{
				Directory.CreateDirectory(d() + "incoming");
				array3[0] = d() + "incoming";
			}
			A_1.a(array3);
			break;
		}
		case "TempFolders":
		{
			string[] array2 = new string[1];
			try
			{
				string text = Environment.GetFolderPath(Environment.SpecialFolder.Personal) + Path.DirectorySeparatorChar + "Lphant" + Path.DirectorySeparatorChar + "Temp";
				Directory.CreateDirectory(text);
				array2[0] = text;
			}
			catch
			{
				Directory.CreateDirectory(d() + "temp");
				array2[0] = d() + "temp";
			}
			A_1.a(array2);
			break;
		}
		case "MessageFilter":
		{
			string[] a_ = new string[0];
			A_1.a(a_);
			break;
		}
		case "RemoteControlPort":
		{
			Random random2 = new Random();
			A_1.a(random2.Next(6000, 8000));
			break;
		}
		case "RemotePassword":
		{
			Random random = new Random();
			byte[] array = new byte[10];
			random.NextBytes(array);
			A_1.a(a(array));
			break;
		}
		case "Language":
			A_1.a(CultureInfo.CurrentCulture.Name);
			break;
		case "OSigEnabled":
			A_1.a(false);
			break;
		case "UpdateServerListFromClient":
			A_1.a(false);
			break;
		case "UpdateServerListFromServer":
			A_1.a(true);
			break;
		case "IPFilterEnabled":
			A_1.a(false);
			break;
		case "ReceiveMessageFromFriendOnly":
			A_1.a(false);
			break;
		case "CompressionMethod":
			A_1.a("Zip");
			break;
		case "StartNextStoppedFile":
			A_1.a(false);
			break;
		case "WebCacheEnabled":
			A_1.a(false);
			break;
		case "WebCacheProxy":
			A_1.a("");
			break;
		case "WebCacheProxyPort":
			A_1.a((ushort)3128);
			break;
		case "WebInterfaceEnabled":
			A_1.a(false);
			break;
		case "WebInterfaceUseNew":
			A_1.a(true);
			break;
		case "TelnetInterfaceEnabled":
			A_1.a(false);
			break;
		case "TelnetInterfacePort":
			A_1.a((ushort)2003);
			break;
		case "UseSyncSockets":
			A_1.a(false);
			break;
		case "BTMaxPeersPerFile":
			A_1.a(700);
			break;
		case "BTMaxConnectionsPerFile":
			A_1.a(35);
			break;
		case "BTMaxConnectionsTotal":
			A_1.a(45);
			break;
		case "BTUpSpeedBalance":
			A_1.a(0.5f);
			break;
		case "BTFixedSpeedBalance":
			A_1.a(true);
			break;
		case "BTAutostartTorrents":
			A_1.a(true);
			break;
		case "BTAutoaddTorrents":
			A_1.a(true);
			break;
		case "BTCopyToIncoming":
			A_1.a(false);
			break;
		case "BTSeedRatio":
			A_1.a(130);
			break;
		case "BTSeedTime":
			A_1.a(0);
			break;
		case "ClientObfuscationEnabled":
			A_1.a(true);
			break;
		case "ClientObfuscationRequested":
			A_1.a(false);
			break;
		case "ServerObfuscationEnabled":
			A_1.a(true);
			break;
		case "BTID":
			A_1.a("");
			break;
		case "WebInterfacePort":
			A_1.a((ushort)0);
			break;
		case "SocketsMode":
			A_1.a(0u);
			break;
		case "UPNPEnabled":
			A_1.a(true);
			break;
		case "KadID":
			A_1.a("");
			break;
		case "KadIP":
			A_1.a(0);
			break;
		case "AutoReconnectKad":
			A_1.a(false);
			break;
		}
	}

	internal void a(object A_0, l6 A_1)
	{
		if (A_1.a() == "MaxDownloadRate")
		{
			float num = l7.c.n("MaxUploadRate");
			float num2 = (float)A_1.b();
			if (num2 < 1f)
			{
				A_1.a(1f);
			}
			if (num * 4f < num2 && num < 9f)
			{
				A_1.a(num * 4f);
			}
		}
		if (A_1.a() == "MaxUploadRate")
		{
			float num3 = (float)A_1.b();
			float num4 = l7.c.n("MaxDownloadRate");
			if (num3 < 1f)
			{
				A_1.a(1f);
			}
			if (num3 * 4f < num4 && num3 < 9f)
			{
				l7.c.b("MaxDownloadRate", num3 * 4f, A_2: false);
			}
		}
		if (A_1.a() == "RemotePassword")
		{
			MD5 mD = MD5.Create();
			byte[] array = null;
			string text = (string)A_1.b();
			array = new byte[text.Length];
			for (int num5 = 0; num5 < text.Length; num5++)
			{
				array[num5] = Convert.ToByte(text[num5]);
			}
			byte[] a_ = mD.ComputeHash(array);
			A_1.a(a(a_));
		}
		if (A_1.a() == "Language")
		{
			l7.d.b(A_1.b().ToString());
		}
		if (A_1.a() == "IPFilterEnabled")
		{
			if ((bool)A_1.b())
			{
				t = new le();
				t.a(d(), "ipfilter", 128);
			}
			else
			{
				t = null;
			}
		}
		if (A_1.a() == "TCPPort")
		{
			ad = true;
			if (A_1.b() != A_1.c())
			{
				if (af && l7.c.c("UPNPEnabled"))
				{
					gg gg2 = new gg();
					af = gg2.b((ushort)A_1.c(), l7.c.t("UDPPort"));
					if (af)
					{
						Thread.Sleep(2500);
					}
					gg gg3 = new gg();
					af = gg3.a((ushort)A_1.b(), l7.c.t("UDPPort"));
					if (af)
					{
						Thread.Sleep(3000);
					}
				}
				l7.e.c();
				l7.e = new eo((ushort)A_1.b());
				l7.e.b();
				l7.g.e();
				l7.g.e();
				global::f.a().k();
			}
		}
		if (A_1.a() == "UDPPort" && A_1.b() != A_1.c())
		{
			if (af && l7.c.c("UPNPEnabled"))
			{
				gg gg4 = new gg();
				af = gg4.b(l7.c.t("TCPPort"), (ushort)A_1.c());
				if (af)
				{
					Thread.Sleep(2500);
				}
				gg gg5 = new gg();
				af = gg5.a(l7.c.t("TCPPort"), (ushort)A_1.b());
				if (af)
				{
					Thread.Sleep(2500);
				}
			}
			o.d();
			o = new hz();
			o.c();
		}
		if (A_1.a() == "TempFolders")
		{
			ArrayList arrayList = new ArrayList((Array)A_1.b());
			ArrayList arrayList2 = new ArrayList((Array)A_1.c());
			foreach (string item in (Array)A_1.c())
			{
				if (!arrayList.Contains(item))
				{
					l7.h.d(item);
				}
			}
			foreach (string item2 in (Array)A_1.b())
			{
				if (!arrayList2.Contains(item2))
				{
					l7.h.e(item2);
				}
			}
		}
		if (A_1.a() == "SharedFolders")
		{
			string text4 = "";
			string text5 = "";
			foreach (string item3 in (Array)A_1.c())
			{
				text4 += item3;
			}
			foreach (string item4 in (Array)A_1.b())
			{
				text5 += item4;
			}
			if (text4 != text5)
			{
				l7.h.o();
				a();
			}
		}
		if (A_1.a() == "WebCacheEnabled" || A_1.a() == "WebCacheProxy" || A_1.a() == "WebCacheProxyPort")
		{
			v.f();
		}
		if (A_1.a() == "TelnetInterfaceEnabled")
		{
			if (!(bool)A_1.b())
			{
				if (y != null)
				{
					y.d();
				}
				y = null;
			}
			else if ((bool)A_1.c() != (bool)A_1.b())
			{
				if (y != null)
				{
					y.d();
				}
				y = new hr(l7.c.t("TelnetInterfacePort"));
				y.c();
			}
		}
		if (A_1.a() == "TelnetInterfacePort")
		{
			if (y != null)
			{
				y.d();
			}
			y = new hr((ushort)A_1.b());
			y.c();
		}
		if (A_1.a() == "UPNPEnabled" && !(bool)A_1.c() && (bool)A_1.b())
		{
			gg gg6 = new gg();
			if (gg6.a(l7.c.t("TCPPort"), l7.c.t("UDPPort")) && l7.g.h() != null && !l7.g.h().ak())
			{
				l7.g.e();
				l7.g.e();
			}
		}
		if (!(A_1.a() == "WebInterfacePort") || (ushort)A_1.b() == (ushort)A_1.c())
		{
			return;
		}
		ushort num6 = (ushort)A_1.b();
		if (num6 > 0 && num6 < ushort.MaxValue)
		{
			if (ac != null)
			{
				ac.c();
				ac = null;
			}
			ac = new de(num6);
			ac.b();
		}
		else if (ac != null)
		{
			ac.c();
			ac = null;
		}
	}

	internal void a(object A_0, ax A_1)
	{
		float num = l7.c.n("MaxUploadRate");
		float num2 = l7.c.n("MaxDownloadRate");
		if (num * 4f < num2 && num < 9f)
		{
			l7.c.b("MaxDownloadRate", num * 4f, A_2: false);
		}
	}

	internal static void b()
	{
		aa.b();
		if (ad)
		{
			l7.c.b("ID", 0);
		}
		else
		{
			l7.c.b("ID", g());
		}
		l7.c.d();
		l7.e.c();
		if (y != null)
		{
			y.d();
		}
		if (ac != null)
		{
			ac.c();
		}
		l7.f.c();
		v.j();
		l7.c.b("AutoReconnect", false);
		l7.g.b("");
		l7.h.b("", A_1: true);
		l7.h.c("");
		l8 l10 = new l8("");
		l10.c();
		l7.l.a(A_0: true);
		ah.b();
		if (global::f.a().b())
		{
			global::f.a().e();
		}
		if (l7.g.h() != null)
		{
			l7.g.h().t();
		}
		l7.h.i();
		if (af && l7.c.c("UPNPEnabled"))
		{
			gg gg2 = new gg();
			gg2.b(l7.c.t("TCPPort"), l7.c.t("UDPPort"));
		}
	}

	internal bool j()
	{
		return l7.e.b();
	}

	internal void l()
	{
		l7.e.c();
	}

	internal int h()
	{
		return l7.f.f();
	}

	public static string a(byte[] A_0)
	{
		if (A_0 == null)
		{
			return "";
		}
		string text = BitConverter.ToString(A_0);
		return text.Replace("-", "");
	}

	public static byte[] b(string A_0)
	{
		byte[] array;
		if (A_0.Length == 32)
		{
			array = new byte[16];
			for (int num = 0; num != 16; num++)
			{
				array[num] = byte.Parse(A_0.Substring(num * 2, 2), NumberStyles.HexNumber);
			}
			return array;
		}
		array = new byte[20];
		for (int num2 = 0; num2 != 20; num2++)
		{
			array[num2] = byte.Parse(A_0.Substring(num2 * 2, 2), NumberStyles.HexNumber);
		}
		return array;
	}

	public static bool a(byte[] A_0, byte[] A_1)
	{
		if (A_0 == null || A_1 == null)
		{
			return false;
		}
		if (A_0.Length != A_1.Length)
		{
			return false;
		}
		if (A_0[0] == A_1[0] && A_0[1] == A_1[1] && A_0[2] == A_1[2] && A_0[3] == A_1[3] && A_0[4] == A_1[4] && A_0[5] == A_1[5] && A_0[6] == A_1[6] && A_0[7] == A_1[7] && A_0[8] == A_1[8] && A_0[9] == A_1[9] && A_0[10] == A_1[10] && A_0[11] == A_1[11] && A_0[12] == A_1[12] && A_0[13] == A_1[13] && A_0[14] == A_1[14])
		{
			return A_0[15] == A_1[15];
		}
		return false;
	}

	internal static bool a(ref byte[] A_0, ref byte[] A_1)
	{
		if (A_0 == null || A_1 == null)
		{
			return false;
		}
		if (A_0.Length != A_1.Length)
		{
			return false;
		}
		if (A_0[0] == A_1[0] && A_0[1] == A_1[1] && A_0[2] == A_1[2] && A_0[3] == A_1[3] && A_0[4] == A_1[4] && A_0[5] == A_1[5] && A_0[6] == A_1[6])
		{
			return A_0[7] == A_1[7];
		}
		return false;
	}

	internal static d0 a(ArrayList A_0, uint A_1, ushort A_2, uint A_3, byte[] A_4)
	{
		d0 result = null;
		lock (A_0.SyncRoot)
		{
			foreach (d0 item in A_0)
			{
				byte[] array = item.bh();
				if (A_4 != null && array != null)
				{
					if (array[0] == A_4[0] && array[1] == A_4[1] && array[2] == A_4[2] && array[3] == A_4[3] && array[4] == A_4[4] && array[5] == A_4[5] && array[6] == A_4[6] && array[7] == A_4[7] && array[8] == A_4[8] && array[9] == A_4[9] && array[10] == A_4[10] && array[11] == A_4[11] && array[12] == A_4[12] && array[13] == A_4[13] && array[14] == A_4[14] && array[15] == A_4[15])
					{
						result = item;
						break;
					}
				}
				else if (A_1 > 16777216)
				{
					if (A_2 > 0)
					{
						if (item.x() == A_1 && item.v() == A_2)
						{
							result = item;
							break;
						}
					}
					else if (item.x() == A_1)
					{
						result = item;
						break;
					}
				}
				else if (item.x() == A_1 && item.v() == A_2 && item.ap() == A_3)
				{
					result = item;
					break;
				}
			}
		}
		return result;
	}

	internal void a(string A_0, ushort A_1)
	{
		if (A_1 != 0 && A_1 < 65531)
		{
			b b10 = new b(A_0, A_1);
			b10.w();
		}
	}

	internal void i()
	{
		l7.g.e();
	}

	internal void n()
	{
		l7.g.b("");
	}

	internal void m()
	{
		l7.h.n();
	}

	internal static void a(int A_0, string A_1, bool A_2, string A_3, ulong A_4, ulong A_5, uint A_6, string A_7, string A_8)
	{
		l7.n = A_0;
		if ((l7.g.h() == null || !l7.g.h().k()) && !global::f.a().f())
		{
			a(A_0);
			return;
		}
		d9 d10 = new d9(A_0: false);
		l7.m.Add(A_0, d10);
		d10.a(A_1, A_2, A_3, A_4, A_5, A_6, A_7, A_8, A_0);
	}

	internal static void c(int A_0)
	{
		d9 d10 = (d9)l7.m[A_0];
		for (int num = 0; num < 5; num++)
		{
			d10?.c();
		}
		if (l7.g.h() != null)
		{
			l7.g.h().y();
		}
	}

	internal static void b(int A_0)
	{
		((d9)l7.m[A_0])?.a();
		if (l7.g.h() != null && l7.g.h().b() == (d9)l7.m[A_0])
		{
			l7.g.h().a((d9)null);
		}
		l7.m.Remove(A_0);
	}

	internal static string a(uint A_0)
	{
		return A_0 switch
		{
			0u => "eMule", 
			5u => "eMule", 
			1u => "cDonkey", 
			2u => "lMule", 
			3u => "aMule", 
			20u => "Lphant", 
			50u => "eDonkeyHybrid", 
			51u => "eDonkey", 
			10u => "mlDonkey", 
			40u => "Shareaza", 
			53u => "old eMule", 
			55u => "?????", 
			_ => "????:" + A_0, 
		};
	}

	internal static void d(f4 A_0)
	{
		e7 a_ = l7.k[0].a(A_0);
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].b(a_);
			}
		}
	}

	internal static void c(f4 A_0)
	{
		e7 a_ = l7.k[0].a(A_0);
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].g(a_);
			}
		}
	}

	internal static void b(f4 A_0)
	{
		e7 a_ = l7.k[0].a(A_0);
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].e(a_);
			}
		}
	}

	internal static void a(f4 A_0)
	{
		e7 a_ = l7.k[0].a(A_0);
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].c(a_);
			}
		}
	}

	internal static void a(Constants.Log A_0, string A_1)
	{
		if (A_0 == Constants.Log.Notify)
		{
			ag = A_1;
		}
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].b(A_0, A_1);
			}
		}
	}

	internal static void b(jw A_0, int A_1)
	{
		jq jq2 = new jq();
		jq2 = l7.k[0].a(A_0);
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].b(jq2, A_1);
			}
		}
	}

	internal static void a(jw A_0, int A_1)
	{
		jq jq2 = new jq();
		jq2 = l7.k[0].a(A_0);
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].d(jq2, A_1);
			}
		}
	}

	internal static void a(ArrayList A_0, int A_1)
	{
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].b(A_0, A_1);
			}
		}
	}

	internal static void a(int A_0)
	{
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].d(A_0);
			}
		}
	}

	internal static void a(object A_0)
	{
		j5 a_ = ((!(A_0 is d0)) ? l7.k[0].a((e0)A_0) : l7.k[0].a((d0)A_0));
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].b(a_);
			}
		}
	}

	internal static void a(d0 A_0, byte[] A_1)
	{
		j5 a_ = l7.k[0].a(A_0);
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].b(a_, A_1);
			}
		}
	}

	internal static void a(b A_0)
	{
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].b(A_0);
			}
		}
	}

	internal static void a(uint A_0, ushort A_1)
	{
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].b(A_0, A_1);
			}
		}
	}

	internal static void a(int A_0, string A_1)
	{
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].a(A_0, A_1);
			}
		}
	}

	internal static void a(int A_0, int A_1)
	{
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].a(A_0, A_1);
			}
		}
	}

	internal static void a(int A_0, object A_1)
	{
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].a(A_0, A_1);
			}
		}
	}

	internal static void a(d0 A_0, string A_1)
	{
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].a(A_0, A_1);
			}
		}
	}

	internal static void a()
	{
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] != null)
			{
				l7.k[num].j();
			}
		}
	}

	internal static void a(string A_0)
	{
		if (l7.c.c("OSigEnabled"))
		{
			if (A_0.Length == 0)
			{
				A_0 = global::ah.a("onlinesig.dat") + "onlinesig.dat";
			}
			FileStream stream;
			try
			{
				stream = File.Open(A_0, FileMode.Create, FileAccess.Write, FileShare.None);
			}
			catch
			{
				return;
			}
			StreamWriter streamWriter = new StreamWriter(stream);
			if (l7.g.h() != null)
			{
				streamWriter.Write("1|");
				streamWriter.Write(l7.g.h().l());
				streamWriter.Write("|");
				streamWriter.Write(l7.g.h().q());
				streamWriter.Write("|");
				streamWriter.Write(l7.g.h().a());
				streamWriter.Write("|");
			}
			else
			{
				streamWriter.Write(0);
			}
			streamWriter.Write("\n");
			streamWriter.Write(l7.h.k());
			streamWriter.Write("|");
			streamWriter.Write(l7.l.i());
			streamWriter.Write("|");
			streamWriter.Write(l7.l.h());
			streamWriter.Close();
		}
	}
}