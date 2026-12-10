using System;
using System.Collections;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Reflection;
using System.Text;
using eLePhant.Classes;
using eLePhant.Resources;
using eLePhant.eDonkey;

namespace eLePhant.WebInterface;

internal class CWebServer
{
	private Hashtable m_Sessions;

	internal Globalization WebGlobalization;

	public CWebServer()
	{
		m_Sessions = new Hashtable();
		WebGlobalization = new Globalization(CKernel.LangDirectory, "interface_", "xml", CKernel.Preferences.GetString("Language"));
	}

	public void ProcessRequest(string path, string extension, string cookie, string queryString, CWebCacheServerConnection cnn)
	{
		CleanSessions();
		if (cookie.Length == 0)
		{
			cookie = m_GenerateCookie();
			CWebServerSession value = new CWebServerSession(path, extension, cookie, queryString, cnn);
			m_Sessions.Add(cookie, value);
			return;
		}
		CWebServerSession cWebServerSession = null;
		if (m_Sessions.ContainsKey(cookie))
		{
			cWebServerSession = (CWebServerSession)m_Sessions[cookie];
		}
		else
		{
			cWebServerSession = new CWebServerSession(path, extension, cookie, queryString, cnn);
			m_Sessions.Add(cookie, cWebServerSession);
		}
		cWebServerSession.Process(path, extension, cookie, queryString, cnn);
	}

	private void CleanSessions()
	{
		ArrayList arrayList = new ArrayList();
		foreach (string key2 in m_Sessions.Keys)
		{
			CWebServerSession cWebServerSession = (CWebServerSession)m_Sessions[key2];
			if (DateTime.Now - cWebServerSession.LastReception > new TimeSpan(0, 30, 0))
			{
				arrayList.Add(key2);
			}
		}
		foreach (string item in arrayList)
		{
			m_Sessions.Remove(item);
		}
	}

	private string m_GenerateCookie()
	{
		Random random = new Random();
		byte[] array = new byte[28];
		random.NextBytes(array);
		return "lphantSessionID=" + Convert.ToBase64String(array);
	}

	public string GetTemplate(string pageName)
	{
		byte[] array;
		try
		{
			Assembly assembly = Assembly.GetAssembly(typeof(CKernel));
			assembly.GetManifestResourceNames();
			Stream manifestResourceStream = assembly.GetManifestResourceStream("eLePhant.WebInterface.Templates.Default." + pageName);
			array = new byte[manifestResourceStream.Length];
			manifestResourceStream.Read(array, 0, (int)manifestResourceStream.Length);
		}
		catch
		{
			string s = "404 NOT FOUND";
			array = Encoding.Default.GetBytes(s);
		}
		return Encoding.Default.GetString(array);
	}

	public byte[] GetFileStatusImage(string strHash)
	{
		//IL_0017: Unknown result type (might be due to invalid IL or missing references)
		//IL_001d: Expected O, but got Unknown
		InterfaceFile downloadFile = CKernel.InterfaceGateway[0].GetDownloadFile(strHash);
		if (downloadFile == null)
		{
			return null;
		}
		Bitmap val = new Bitmap(90, 15);
		Graphics val2 = Graphics.FromImage((Image)(object)val);
		val2.Clear(Color.Red);
		DrawBar(downloadFile, val2, new Rectangle(0, 0, 90, 15), PercentBar: true, PercentNumber: true);
		val2.Flush();
		MemoryStream memoryStream = new MemoryStream();
		((Image)val).Save((Stream)memoryStream, ImageFormat.Gif);
		byte[] array = new byte[memoryStream.Length];
		memoryStream.Seek(0L, SeekOrigin.Begin);
		memoryStream.Read(array, 0, (int)memoryStream.Length);
		return array;
	}

	public byte[] GetImage(string imageName)
	{
		if (imageName.Length == 32)
		{
			return GetFileStatusImage(imageName);
		}
		byte[] array;
		try
		{
			Assembly assembly = Assembly.GetAssembly(typeof(CeLePhantResources));
			string text = ".gif";
			Stream manifestResourceStream = assembly.GetManifestResourceStream("eLePhantRes.Classic." + imageName + text);
			if (manifestResourceStream == null)
			{
				text = ".bmp";
				manifestResourceStream = assembly.GetManifestResourceStream("eLePhantRes.Classic." + imageName + text);
			}
			if (manifestResourceStream == null)
			{
				text = ".ico";
				manifestResourceStream = assembly.GetManifestResourceStream("eLePhantRes.Classic." + imageName + text);
			}
			if (manifestResourceStream == null)
			{
				text = ".jpg";
				manifestResourceStream = assembly.GetManifestResourceStream("eLePhantRes.Classic." + imageName + text);
			}
			if (text != ".gif" && text != ".jpg")
			{
				Image val = Image.FromStream(manifestResourceStream);
				Stream stream = new MemoryStream();
				val.Save(stream, ImageFormat.Gif);
				array = new byte[stream.Length];
				stream.Seek(0L, SeekOrigin.Begin);
				stream.Read(array, 0, (int)stream.Length);
			}
			else
			{
				array = new byte[manifestResourceStream.Length];
				manifestResourceStream.Read(array, 0, (int)manifestResourceStream.Length);
			}
		}
		catch
		{
			array = null;
		}
		return array;
	}

	public static void DrawBar(InterfaceFile file, Graphics g, Rectangle rec, bool PercentBar, bool PercentNumber)
	{
		//IL_02a9: Unknown result type (might be due to invalid IL or missing references)
		//IL_02b0: Expected O, but got Unknown
		//IL_0311: Unknown result type (might be due to invalid IL or missing references)
		//IL_031b: Unknown result type (might be due to invalid IL or missing references)
		//IL_032b: Expected O, but got Unknown
		//IL_032b: Expected O, but got Unknown
		//IL_0245: Unknown result type (might be due to invalid IL or missing references)
		//IL_024b: Expected O, but got Unknown
		//IL_01a0: Unknown result type (might be due to invalid IL or missing references)
		//IL_01a6: Expected O, but got Unknown
		Color color = Color.Gold;
		int num = 0;
		Rectangle rectangle = new Rectangle(rec.Left, rec.Top, rec.Width, rec.Height);
		Color color2 = Color.Red;
		int num2 = rectangle.Left;
		int num3 = 0;
		for (int i = 0; i < file.ChunksStatus.Length; i++)
		{
			num3 = (int)decimal.Round((decimal)(rectangle.Right - num2 - num) / (decimal)(file.ChunksStatus.Length - i + 1), 0);
			color2 = file.ChunksStatus[i] switch
			{
				3 => (file.Status != 9) ? Color.Black : Color.Green, 
				0 => Color.Red, 
				1 => Color.Gray, 
				2 => Color.LightGray, 
				4 => Color.Yellow, 
				_ => Color.Red, 
			};
			if (file.ChunksStatus[i] == 0 && file.ChunksAvaibility != null && file.ChunksAvaibility[i] > 0)
			{
				int num4 = file.ChunksAvaibility[i] * 4;
				if (num4 > 200)
				{
					num4 = 200;
				}
				num4 = Math.Abs(200 - num4);
				color2 = Color.FromArgb(255, num4, num4, 255);
			}
			try
			{
				if (num3 <= 0)
				{
					continue;
				}
				if (color != color2)
				{
					if (color == Color.Gold)
					{
						color = color2;
						num += num3;
						continue;
					}
					Color color3 = color;
					num += num3;
					LinearGradientBrush val = new LinearGradientBrush(new Rectangle(num2, rectangle.Top, num, rectangle.Height), color, color3, 90f);
					g.FillRectangle((Brush)(object)val, num2, rectangle.Top, num, rectangle.Height);
					num2 += num;
					num = 0;
					color = color2;
				}
				else
				{
					num += num3;
				}
			}
			catch
			{
				num2 += num;
			}
		}
		if (num2 < rectangle.Right)
		{
			try
			{
				Color color3 = color;
				num += num3;
				if (num + num2 >= rectangle.Right)
				{
					num = rectangle.Right - num2 - 1;
				}
				LinearGradientBrush val = new LinearGradientBrush(new Rectangle(num2, rectangle.Top, num, rectangle.Height), color2, color3, 90f);
				g.FillRectangle((Brush)(object)val, num2, rectangle.Top, num, rectangle.Height);
			}
			catch
			{
			}
		}
		decimal percentCompleted = file.PercentCompleted;
		if (PercentBar)
		{
			int num5 = (int)(percentCompleted * (decimal)(rec.Right - rec.Left));
			Pen val2 = new Pen(Color.FromArgb(82, 246, 91), 2f);
			g.DrawLine(val2, rec.Left, rec.Top + 1, rec.Left + num5, rec.Top + 1);
		}
		if (PercentNumber)
		{
			g.DrawString((byte)(percentCompleted * 100m) + " %", new Font("Microsoft Sans Serif", 7.25f, (GraphicsUnit)3), (Brush)new SolidBrush(Color.White), (RectangleF)rectangle);
		}
	}
}
